"""Local FT packaging only. stdin is a private pipe, never a filename or argv key."""
import hashlib, json, os, pathlib, re, shutil, subprocess, sys, tarfile, tempfile, zipfile

P = pathlib.Path

def require(ok):
    if not ok:
        raise ValueError("FT_INPUT_REJECTED")

def sha(data):
    return hashlib.sha256(data).hexdigest()

def save(p, data):
    p.parent.mkdir(parents=True, exist_ok=True)
    with p.open("xb") as stream:
        stream.write(data)

def unpack(folder, dest, name, digest):
    data = folder / (name + ".zip")
    require(sha(data.read_bytes()) == digest)
    with zipfile.ZipFile(data) as z:
        require(sum(f.file_size for f in z.infolist()) < 268435456)
        for f in z.infolist():
            parts = f.filename.split("/")
            require(all(re.fullmatch(r"[a-zA-Z0-9_.-]+", s) and s not in (".","..") for s in parts))
            save(dest.joinpath(*parts), z.read(f))

def pack(folder, tmp):
    info = json.loads((folder / "verified.json").read_text(encoding="utf-8-sig"))
    require(folder.name == ".ft-transform-" + str(info["run"]))
    require(not (folder / "debug-kit.tar.gz").exists())
    core, web, src = tmp/"core", tmp/"web", tmp/"src"
    unpack(folder, core, "core", info["core_zip"])
    unpack(folder, web, "web", info["web_zip"])
    require((core/"SOURCE").read_text().split() == [info["commit"],info["tree"]])
    binary = core/"genezis-core"
    info["core_digest"] = sha(binary.read_bytes())
    require((core/"SHA256SUMS").read_text().split() == [info["core_digest"], "genezis-core"])
    require((web/"index.html").is_file() and (web/"vendor/telegram-web-app.js").is_file())
    info["web_digest"] = sha("".join(sha(p.read_bytes())+"  "+str(p.relative_to(web))+"\n"
        for p in sorted(web.rglob("*")) if p.is_file()).encode())
    old = folder.parent/".ft-49106218738/owner-kit.tar.gz"
    require(sha(old.read_bytes()) == "7ddf4a9f1bb4d2979d3928bb156154854a572bd4cff5cee7bbe1033a9e075b65")
    with tarfile.open(old) as retained:
        for path in ["operator/genezis-ft-base","operator/genezis-ft-initial-trust"] + [
            "signed/migrations/"+s for s in ["phase0.sql","1_identity_session.sql","2_mfa.sql","3_identity_bootstrap.sql"]]:
            member = retained.getmember("./"+path)
            require(member.isfile())
            save(tmp/path, retained.extractfile(member).read())
    with tarfile.open(folder/"source.tar") as repo:
        require(repo.pax_headers.get("comment")==info["commit"])
        for f in repo:
            if f.name in ("Cargo.lock","apps/mini-app/vendor-lock.json","apps/mini-app/package-lock.json","scripts/release/ft_base.py") or f.name.startswith("deploy/vds/"):
                if f.isdir():
                    continue
                require(f.isfile() and not P(f.name).is_absolute() and ".." not in P(f.name).parts)
                save(src/f.name,repo.extractfile(f).read())
    require(subprocess.check_output(["stat","-f","-c","%T",str(tmp)]).strip()==b"tmpfs")
    key = tmp/"one-use.pem"
    save(key, sys.stdin.buffer.read(1024))
    key.chmod(0o600)
    pub = subprocess.check_output(["openssl","pkey","-in",str(key),"-pubout"])
    info["key_pin"] = sha(subprocess.check_output(["openssl","pkey","-pubin","-outform","DER"],input=pub))
    inputs = dict(repo=src,core=binary,web=web,phase0=tmp/"signed/migrations/phase0.sql",
        schema10=tmp/"signed/migrations/1_identity_session.sql",schema11=tmp/"signed/migrations/2_mfa.sql",
        schema3=tmp/"signed/migrations/3_identity_bootstrap.sql",base_helper=tmp/"operator/genezis-ft-base",
        initial_trust_cli=tmp/"operator/genezis-ft-initial-trust",operator_key=key,
        initial_trust_cli_sha256="399532077639bdbcb316a407cb0898a1caa191d4f9622c92c6b846ed26f96aed",
        base_helper_sha256="999166396840cd069848018b2d84dc1873a5381893801949d146831d1e7a7219",
        deployment_id="genezis-ft-01",release_id="ft-debug-"+str(info["run"]),source_commit=info["commit"],
        source_tree=info["tree"],source_epoch=info["epoch"],core_sha256=info["core_digest"],debug_build=info)
    save(tmp/"input.json",json.dumps(inputs,default=str).encode())
    kit=tmp/"debug-kit"
    env=dict(PATH="/usr/local/bin:/usr/bin:/bin",GENEZIS_FT_PROFILE="operator-v1",GENEZIS_FT_CONTINUOUS="1",GENEZIS_FT_DEBUG_PACK="1")
    subprocess.run(["bash",str(P(__file__).with_name("ft_package.sh")),str(tmp/"input.json"),str(kit)],env=env,check=True)
    key.unlink()
    save(tmp/"debug.pub",pub)
    subprocess.run(["openssl","pkeyutl","-verify","-rawin","-pubin","-inkey",str(tmp/"debug.pub"),
        "-in","KIT_SHA256SUMS","-sigfile","KIT_SIGNATURE"],cwd=kit,check=True)
    subprocess.run(["sha256sum","--status","-c","KIT_SHA256SUMS"],cwd=kit,check=True)
    for name in ["debug.pub","debug-kit.tar.gz.sha256","debug-kit.tar.gz"]:
        save(folder/name,(tmp/name).read_bytes())
    print("FT_DEBUG_KIT_VERIFIED",info["commit"],info["key_pin"])

if __name__=="__main__":
    os.umask(0o077)
    if not __debug__ or sys.stdin.isatty(): sys.exit(64)
    with tempfile.TemporaryDirectory(dir="/dev/shm") as tmp:
        pack(P(sys.argv[1]).resolve(), P(tmp))
