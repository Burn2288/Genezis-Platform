"""Run python3 -B test_op_auth.py. Transport replaced before any connection."""
import base64
import contextlib
import datetime as dt
import io
import json
import tempfile
from unittest.mock import patch

import op_auth as op


def expiry(seconds):
    return (dt.datetime.now(dt.timezone.utc) + dt.timedelta(seconds=seconds)).strftime("%Y-%m-%dT%H:%M:%SZ")


secret = base64.urlsafe_b64encode(bytes(32)).decode().rstrip("=")
binding = dict(action="OpJitDecide", phase="JIT_DECIDE", case_id="case1", target_id="jit1",
               target_version=3, intent_digest="a"*64, step_schema_version=None)
roles = ["REQUESTER"]
mismatch = False
pending = True
calls = []


class Broker:
    status = 200

    def __init__(self, host, **kwargs):
        assert host == "op.invalid" and kwargs["context"].check_hostname

    def request(self, method, path, raw, headers):
        assert method == "POST" and path.startswith("/v2/op/contracts/") and "Cookie" not in headers
        assert headers["X-Contract-Manifest"] == "2" and secret.encode() not in raw
        req = json.loads(raw)
        cmd = path.split("/")[-1]
        calls.append(cmd)
        data = req["input"]
        auth = headers.get("Authorization", "")
        if cmd == "CR-02.op.session.establish.v1":
            assert auth.startswith("OpInit ") and data == dict(challenge_id="login")
            row = dict(state="ISSUED", session_id="s", session_secret=secret, session_version=1,
                       principal_id="p", factor_id="f", expires_at=expiry(3600))
            if pending:
                row = {k: "PENDING" if k == "state" else None for k in row}
        elif data.get("purpose") == "LOGIN":
            assert not auth and data["action_binding"] is None and data["roster_id"] == "r"
            row = dict(challenge_id="login", init_secret=secret, expires_at=expiry(290),
                       authorize_url="https://provider.invalid/login")
        else:
            assert auth.startswith("OpSession ")
            if cmd == "CR-02.op.session.read.v1":
                row = dict(session_id="s", principal_id="p", factor_id="f", roles=roles, state="ACTIVE",
                           expires_at=expiry(3600), identity_epoch=1, role_epoch=1, auth_generation=1,
                           version=4, principal_version=1, principal_state="ACTIVE", factor_version=1,
                           factor_state="ACTIVE", factor_method="EXTERNAL_FIDO2", factor_fingerprint="b"*64,
                           credential_epoch=1, trust_version=1, active_sessions=[])
            elif cmd == "CR-02.op.challenge.begin.v1":
                assert data["purpose"] == "STEP_UP" and data["action_binding"] == binding
                row = dict(challenge_id="step", init_secret=secret, expires_at=expiry(290),
                           authorize_url="https://provider.invalid/step")
            elif cmd == "CR-14.op.proof.establish.v1":
                assert headers["X-OP-Initiator"] and data["challenge_id"] == "step"
                row = dict(proof_id="proof", state="ACTIVE", expires_at=expiry(110),
                           action_binding=dict(binding, target_version=4) if mismatch else binding)
            else:
                assert cmd == "CR-02.op.session.revoke.v1" and data == dict(session_id="s", expected_version=4)
                row = dict(session_id="s", version=5, state="REVOKED", receipt_id="rr")
        self.raw = op.encode(dict(result=row, request_id=req["request_id"], correlation_id="fixture"))

    def getresponse(self):
        return self

    def getheader(self, key):
        return None

    def read(self, limit):
        return self.raw[:limit]

    def close(self):
        pass


with contextlib.ExitStack() as stack:
    stack.enter_context(patch.object(op.http.client, "HTTPSConnection", Broker))
    files = [stack.enter_context(tempfile.TemporaryFile()) for _ in range(5)]
    init, session, intent, step, proof = [str(f.fileno()) for f in files]
    op.write_fd(int(intent), binding)

    def run(*args):
        for f in files:
            f.seek(0)
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            op.main(["--op-origin","https://op.invalid","--deployment","d",*args])
        assert secret not in output.getvalue()
        return output.getvalue().strip()

    provider = ["--provider","fido","--provider-origin","https://provider.invalid"]
    assert run("login","begin",*provider,"--roster","r","--out-fd",init).endswith("/login")
    login = ["login","complete","--init-fd",init,"--out-fd",session]
    assert run(*login) == "PENDING"
    pending = False
    assert run(*login) == "ISSUED"
    current = ["--session-fd",session]
    assert json.loads(run("session","read",*current))["version"] == 4
    action = [*current,"--binding-fd",intent]
    begin = ["proof","begin",*action,*provider,"--out-fd",step]
    try:
        run(*begin)
        raise AssertionError("requester accepted")
    except ValueError:
        assert calls[-1] == "CR-02.op.session.read.v1"
    roles = ["AUTHORIZER"]
    assert run(*begin).endswith("/step")
    complete = ["proof","complete",*action,"--init-fd",step,"--out-fd",proof]
    mismatch = True
    try:
        run(*complete)
        raise AssertionError("changed action accepted")
    except ValueError:
        assert files[-1].tell() == 0
    mismatch = False
    assert run(*complete) == "PROOF_ACTIVE"
    assert run("session","revoke",*current) == "REVOKED"
    print("PASS native OP_AUTH, private FD, pending login, role, proof binding and revoke")
