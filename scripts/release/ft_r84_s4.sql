-- FUNCTIONAL_TEST only. Apply after ft_platform_help, ft_r84_s1 and ft_r84_s2.
-- Backup/restore the entire PostgreSQL database in one consistent snapshot:
-- ft_platform.help_file and help_part (bytea) together with help_event and
-- help_ticket. No filesystem path, public object or separate volume.
-- Unbound drafts expire after 2h. Every upload sweeps expired drafts and
-- their parts. A maintenance owner may also run the same DELETE when idle.
BEGIN;
CREATE TABLE ft_platform.help_file (
 id uuid PRIMARY KEY,
 uploader text NOT NULL,
 staff boolean NOT NULL,
 original_name text NOT NULL,
 mime text NOT NULL CHECK(mime IN ('image/png','image/jpeg','image/webp')),
 bytes integer NOT NULL CHECK(bytes BETWEEN 1 AND 10485760),
 received integer NOT NULL DEFAULT 0 CHECK(received BETWEEN 0 AND bytes),
 expires timestamptz DEFAULT clock_timestamp()+interval '2 hours',
 ticket uuid,
 version integer,
 position_no integer CHECK(position_no BETWEEN 1 AND 3),
 FOREIGN KEY(ticket,version) REFERENCES ft_platform.help_event(ticket,version) MATCH FULL,
 UNIQUE(ticket,version,position_no),
 CHECK((ticket IS NULL)=(expires IS NOT NULL) AND (ticket IS NULL)=(position_no IS NULL))
);
CREATE INDEX ON ft_platform.help_file(expires) WHERE expires IS NOT NULL;
CREATE INDEX ON ft_platform.help_file(uploader) WHERE expires IS NOT NULL;
CREATE TABLE ft_platform.help_part (
 file_id uuid REFERENCES ft_platform.help_file(id) ON DELETE CASCADE,
 start_at integer NOT NULL CHECK(start_at>=0 AND start_at%36864=0),
 content bytea NOT NULL CHECK(octet_length(content) BETWEEN 1 AND 36864),
 PRIMARY KEY(file_id,start_at)
);
REVOKE ALL ON ft_platform.help_file,ft_platform.help_part FROM PUBLIC,genezis_runtime;

-- Verify container signatures, dimensions and structural boundaries. No
-- server-side rendering. Browser must also decode before selection/display.
CREATE FUNCTION ft_platform.help_image(b bytea, mime text)
RETURNS boolean LANGUAGE plpgsql IMMUTABLE STRICT SET search_path=pg_catalog AS $$
DECLARE
 n int:=octet_length(b);
 p int;
 size bigint;
 tag text;
 w bigint;
 h bigint;
 image_found boolean:=false;
 segments int:=0;
BEGIN
 IF n<24 THEN RETURN false; END IF;
 IF mime='image/png' THEN
   IF substring(b,1,16)<>decode('89504e470d0a1a0a0000000d49484452','hex') OR
      substring(b,n-11,12)<>decode('0000000049454e44ae426082','hex') THEN RETURN false; END IF;
   w:=('x'||encode(substring(b,17,4),'hex'))::bit(32)::bigint;
   h:=('x'||encode(substring(b,21,4),'hex'))::bit(32)::bigint;
   p:=33;
   WHILE p+12<=n-12 LOOP
     segments:=segments+1;
     IF segments>8192 THEN RETURN false; END IF;
     size:=('x'||encode(substring(b,p+1,4),'hex'))::bit(32)::bigint;
     IF size>n-p-24 THEN RETURN false; END IF;
     IF substring(b,p+5,4)=decode('49444154','hex') AND size>0 THEN image_found:=true; END IF;
     p:=p+12+size;
   END LOOP;
   IF p<>n-12 THEN RETURN false; END IF;
 ELSIF mime='image/jpeg' THEN
   IF substring(b,1,3)<>decode('ffd8ff','hex') OR substring(b,n-1,2)<>decode('ffd9','hex') THEN RETURN false; END IF;
   p:=2;
   WHILE p+4<n LOOP
     segments:=segments+1;
     IF segments>8192 THEN RETURN false; END IF;
     IF get_byte(b,p)<>255 THEN RETURN false; END IF;
     tag:=encode(substring(b,p+2,1),'hex');
     size:=get_byte(b,p+2)*256+get_byte(b,p+3);
     IF size<2 OR p+size+2>n-2 THEN RETURN false; END IF;
     IF tag IN ('c0','c1','c2') AND size>=11 THEN
       h:=get_byte(b,p+5)*256+get_byte(b,p+6);
       w:=get_byte(b,p+7)*256+get_byte(b,p+8);
     ELSIF tag='da' THEN
       image_found:=size>=8 AND p+size+2<n-2;
       EXIT;
     END IF;
     p:=p+size+2;
   END LOOP;
 ELSIF mime='image/webp' THEN
   IF substring(b,1,4)<>decode('52494646','hex') OR substring(b,9,4)<>decode('57454250','hex')
     OR get_byte(b,4)+256*get_byte(b,5)+65536*get_byte(b,6)+16777216::bigint*get_byte(b,7)<>n-8
   THEN RETURN false; END IF;
   p:=12;
   WHILE p+8<=n LOOP
     segments:=segments+1;
     IF segments>8192 THEN RETURN false; END IF;
     tag:=encode(substring(b,p+1,4),'hex');
     size:=get_byte(b,p+4)+256*get_byte(b,p+5)+65536*get_byte(b,p+6)+16777216::bigint*get_byte(b,p+7);
     p:=p+8;
     IF size>n-p THEN RETURN false; END IF;
     IF tag='56503820' AND size>10 AND substring(b,p+4,3)=decode('9d012a','hex') THEN
       w:=(get_byte(b,p+6)+256*get_byte(b,p+7)) & 16383;
       h:=(get_byte(b,p+8)+256*get_byte(b,p+9)) & 16383;
       image_found:=true;
     ELSIF tag='5650384c' AND size>5 AND get_byte(b,p)=47 THEN
       w:=1+get_byte(b,p+1)+256*(get_byte(b,p+2)&63);
       h:=1+(get_byte(b,p+2)>>6)+4*get_byte(b,p+3)+1024*(get_byte(b,p+4)&15);
       image_found:=true;
     END IF;
     p:=p+size+size%2;
   END LOOP;
   IF p<>n THEN RETURN false; END IF;
 END IF;
 RETURN coalesce(image_found AND w>0 AND h>0 AND w*h<=40000000,false);
END $$;
REVOKE ALL ON FUNCTION ft_platform.help_image(bytea,text) FROM PUBLIC;

CREATE FUNCTION ft_platform.help_with_files(sid text,owner_pin text,req jsonb)
RETURNS text LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE
 i jsonb:=req->'input';
 op text:=i->>'action';
 ids jsonb:=coalesce(i->'files','[]');
 rid text:=req->>'request_id';
 raw text;
 answer jsonb;
 who text;
 staff_mode boolean;
 fid uuid;
 f ft_platform.help_file;
 part bytea;
 pos int;
 total int:=0;
 ev ft_platform.help_event;
 existing jsonb;
 events jsonb;
BEGIN
 IF jsonb_typeof(i->'staff') IS DISTINCT FROM 'boolean' OR jsonb_typeof(ids)<>'array'
 THEN RETURN 'denied'; END IF;
 staff_mode:=(i->>'staff')::boolean;
 IF jsonb_array_length(ids)>3 OR (ids<>'[]' AND op NOT IN ('create','reply')) THEN RETURN 'denied'; END IF;
 IF op IN ('upload','discard','download','create','reply') THEN
   -- dispatch locks the application row for the transaction, serializing
   -- concurrent retries, grant changes and event binding.
   raw:=ft_platform.dispatch(sid,owner_pin,'{"operation":"context"}'::jsonb);
   IF raw IS NULL OR raw='denied' THEN RETURN 'denied'; END IF;
   who:=raw::jsonb->>'subject_id';
   IF who IS NULL THEN RETURN 'denied'; END IF;
 END IF;
 IF op IN ('upload','discard','download') THEN
   -- Reuse the current queue authorization, including delegated access.
   raw:=ft_platform.platform_help(sid,owner_pin,jsonb_set(req,'{input}',
     jsonb_build_object('action','list','staff',staff_mode,'offset',0)));
   IF raw IS NULL OR raw IN ('denied','conflict') THEN RETURN 'denied'; END IF;
   fid:=(i->>'file_id')::uuid;
   IF fid IS NULL THEN RETURN 'denied'; END IF;
   IF op='discard' THEN
     DELETE FROM ft_platform.help_file WHERE id=fid AND uploader=who AND staff=staff_mode AND ticket IS NULL;
     RETURN '{"discarded":true}';
   END IF;
   IF coalesce(i->>'offset','') !~ '^[0-9]{1,8}$' THEN RETURN 'denied'; END IF;
   pos:=(i->>'offset')::int;
   IF pos%36864<>0 THEN RETURN 'denied'; END IF;
   IF op='download' THEN
     SELECT p.content INTO part FROM ft_platform.help_part p
       JOIN ft_platform.help_file a ON a.id=p.file_id
       JOIN ft_platform.help_ticket t ON t.id=a.ticket
       WHERE a.id=fid AND p.start_at=pos AND (staff_mode OR t.author=who);
     IF NOT FOUND THEN RETURN 'denied'; END IF;
     RETURN jsonb_build_object('data',replace(encode(part,'base64'),chr(10),''))::text;
   END IF;
   IF jsonb_typeof(i->'name') IS DISTINCT FROM 'string'
     OR jsonb_typeof(i->'data') IS DISTINCT FROM 'string'
     OR coalesce(i->>'size','') !~ '^[0-9]{1,8}$' OR translate(i->>'data','ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=','')<>''
     OR length(i->>'data')>49152 OR (i->>'size')::int NOT BETWEEN 1 AND 10485760
     OR coalesce(i->>'mime','') NOT IN ('image/png','image/jpeg','image/webp')
     OR length(coalesce(btrim(i->>'name'),'')) NOT BETWEEN 1 AND 180
     OR (i->>'name') ~ '[[:cntrl:]/]' OR strpos(i->>'name',chr(92))>0
   THEN RETURN 'denied'; END IF;
   part:=decode(i->>'data','base64');
   IF pos>=(i->>'size')::int OR octet_length(part)<>least(36864,(i->>'size')::int-pos) THEN RETURN 'denied'; END IF;
   DELETE FROM ft_platform.help_file WHERE expires<=clock_timestamp();
   SELECT * INTO f FROM ft_platform.help_file WHERE id=fid FOR UPDATE;
   IF NOT FOUND THEN
     IF pos<>0 OR (SELECT count(*) FROM ft_platform.help_file WHERE uploader=who AND ticket IS NULL)>=12
     THEN RETURN 'denied'; END IF;
     INSERT INTO ft_platform.help_file(id,uploader,staff,original_name,mime,bytes)
       VALUES(fid,who,staff_mode,i->>'name',i->>'mime',(i->>'size')::int) RETURNING * INTO f;
   END IF;
   IF f.uploader<>who OR f.staff<>staff_mode OR f.ticket IS NOT NULL OR f.received<pos
      OR f.bytes<>(i->>'size')::int OR f.original_name<>i->>'name' OR f.mime<>i->>'mime'
   THEN RETURN 'denied'; END IF;
   IF f.received=pos THEN
     INSERT INTO ft_platform.help_part VALUES(fid,pos,part);
     UPDATE ft_platform.help_file SET received=received+octet_length(part) WHERE id=fid RETURNING * INTO f;
     IF f.received=f.bytes AND NOT ft_platform.help_image(
        (SELECT string_agg(content,''::bytea ORDER BY start_at) FROM ft_platform.help_part WHERE file_id=fid),f.mime)
     THEN RAISE EXCEPTION USING ERRCODE='P8404'; END IF;
   ELSIF NOT EXISTS(SELECT FROM ft_platform.help_part WHERE file_id=fid AND start_at=pos AND content=part)
   THEN RETURN 'conflict'; END IF;
   RETURN jsonb_build_object('received',f.received)::text;
 END IF;

 IF op IN ('create','reply') THEN
   SELECT * INTO ev FROM ft_platform.help_event WHERE actor=who AND request_id=rid;
   IF FOUND THEN
     SELECT coalesce(jsonb_agg(id ORDER BY position_no),'[]') INTO existing
       FROM ft_platform.help_file WHERE ticket=ev.ticket AND version=ev.version;
     IF existing<>ids THEN RETURN 'conflict'; END IF;
   ELSE
     IF (SELECT count(DISTINCT value) FROM jsonb_array_elements_text(ids))<>jsonb_array_length(ids)
     THEN RETURN 'denied'; END IF;
     FOR fid IN SELECT value::uuid FROM jsonb_array_elements_text(ids) LOOP
       SELECT * INTO f FROM ft_platform.help_file WHERE id=fid AND uploader=who AND staff=staff_mode
         AND ticket IS NULL AND expires>clock_timestamp() AND received=bytes FOR UPDATE;
       IF NOT FOUND OR NOT (ids ? fid::text) THEN RETURN 'denied'; END IF;
       total:=total+f.bytes;
       IF total>20971520 THEN RETURN 'denied'; END IF;
     END LOOP;
   END IF;
 END IF;
 raw:=ft_platform.platform_help(sid,owner_pin,req#-'{input,files}');
 IF raw IS NULL OR raw IN ('denied','conflict') THEN RETURN raw; END IF;
 answer:=raw::jsonb;
 IF ids<>'[]' AND ev.ticket IS NULL THEN
   SELECT * INTO STRICT ev FROM ft_platform.help_event WHERE actor=who AND request_id=rid;
   UPDATE ft_platform.help_file SET ticket=ev.ticket,version=ev.version,expires=NULL,position_no=x.ord
     FROM jsonb_array_elements_text(ids) WITH ORDINALITY AS x(val,ord)
     WHERE id=x.val::uuid;
 END IF;
 IF answer#>'{ticket,events}' IS NOT NULL THEN
   SELECT jsonb_agg(e.item||jsonb_build_object('files',coalesce((
     SELECT jsonb_agg(jsonb_build_object('id',id,'name',original_name,'mime',mime,'size',bytes) ORDER BY position_no)
     FROM ft_platform.help_file WHERE ticket=(answer#>>'{ticket,id}')::uuid AND version=e.ord
   ),'[]')) ORDER BY e.ord) INTO events
   FROM jsonb_array_elements(answer#>'{ticket,events}') WITH ORDINALITY AS e(item,ord);
   answer:=jsonb_set(answer,'{ticket,events}',coalesce(events,'[]'));
 END IF;
 RETURN answer::text;
EXCEPTION WHEN invalid_text_representation OR invalid_parameter_value OR SQLSTATE 'P8404' THEN RETURN 'denied';
END $$;
REVOKE ALL ON FUNCTION ft_platform.help_with_files(text,text,jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION ft_platform.help_with_files(text,text,jsonb) TO genezis_runtime;
COMMIT;
