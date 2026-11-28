"""Offline public test vectors. Fixed public-domain fixture key, never a real credential.
This encodes synthetic WebAuthn payloads only; no product verifier or browser runs.
"""
import base64,hashlib,json
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import ec

def b64(value):return base64.urlsafe_b64encode(value).decode().rstrip('=')
def cbor(value):
    def head(kind,n):
        if n<24:return bytes([(kind<<5)|n])
        if n<256:return bytes([(kind<<5)|24,n])
        if n<65536:return bytes([(kind<<5)|25])+n.to_bytes(2,'big')
        return bytes([(kind<<5)|26])+n.to_bytes(4,'big')
    if isinstance(value,int):return head(0,value)if value>=0 else head(1,-value-1)
    if isinstance(value,bytes):return head(2,len(value))+value
    if isinstance(value,str):
        encoded=value.encode();return head(3,len(encoded))+encoded
    if isinstance(value,dict):return head(5,len(value))+b''.join(cbor(k)+cbor(v)for k,v in value.items())
    raise TypeError(type(value))

def make(prefix,challenge,assertion=False):
    # Scalar 1 is deliberately public test data, not generated service key material.
    key=ec.derive_private_key(1,ec.SECP256R1());public=key.public_key().public_numbers()
    credential=hashlib.sha256((prefix+':credential').encode()).digest()[:16]
    rp='fixture.invalid';client={'type':'webauthn.get'if assertion else 'webauthn.create','challenge':challenge,'origin':'https://'+rp,'crossOrigin':False}
    client_bytes=json.dumps(client,separators=(',',':')).encode();rp_hash=hashlib.sha256(rp.encode()).digest()
    if assertion:
        auth=rp_hash+b'\x05'+(1).to_bytes(4,'big');signed=auth+hashlib.sha256(client_bytes).digest()
        signature=key.sign(signed,ec.ECDSA(hashes.SHA256(),deterministic_signing=True))
        response={'kind':'WEBAUTHN_ASSERTION','id':b64(credential),'rawId':b64(credential),'type':'public-key','response':{'clientDataJSON':b64(client_bytes),'authenticatorData':b64(auth),'signature':b64(signature),'userHandle':None}}
    else:
        cose=cbor({1:2,3:-7,-1:1,-2:public.x.to_bytes(32,'big'),-3:public.y.to_bytes(32,'big')})
        auth=rp_hash+b'\x45'+bytes(4)+bytes(16)+len(credential).to_bytes(2,'big')+credential+cose
        response={'kind':'WEBAUTHN_REGISTRATION','id':b64(credential),'rawId':b64(credential),'type':'public-key','response':{'clientDataJSON':b64(client_bytes),'attestationObject':b64(cbor({'fmt':'none','attStmt':{},'authData':auth}))},'authenticatorAttachment':'platform'}
    return response,{'fixture_only':True,'key_status':'PUBLIC_KNOWN_TEST_KEY_NEVER_DEPLOY','rp_id':rp,'origin':'https://'+rp,'credential_id':b64(credential),'public_key_x':b64(public.x.to_bytes(32,'big')),'public_key_y':b64(public.y.to_bytes(32,'big')),'challenge':challenge,'user_verification_required':True,'runtime_verifier':'NOT_RUN'}
