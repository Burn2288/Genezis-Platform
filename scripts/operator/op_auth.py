"""Native OP_AUTH client. Never use a tenant credential or the synthetic harness."""
import argparse
import base64
import datetime as dt
import http.client
import json
import os
from pathlib import Path
import secrets
import ssl
import stat
import sys
from urllib.parse import urlsplit

from jsonschema import Draft202012Validator, FormatChecker

D2 = Path(__file__).resolve().parents[2] / "docs/d2/v2"
SCHEMA = json.loads((D2 / "schemas/op-security.schema.json").read_text())
ROUTES = {
    "OpChallengeBegin": "CR-02.op.challenge.begin.v1",
    "OpSessionEstablish": "CR-02.op.session.establish.v1",
    "OpSessionRead": "CR-02.op.session.read.v1",
    "OpSessionRevoke": "CR-02.op.session.revoke.v1",
    "OpProofEstablish": "CR-14.op.proof.establish.v1",
}
LIMIT = 8192


def require(ok):
    if not ok:
        raise ValueError("OP validation failed")


def validate(kind, obj):
    schema = {"$defs": SCHEMA["$defs"], "$ref": "#/$defs/" + kind}
    Draft202012Validator(schema, format_checker=FormatChecker()).validate(obj)
    return obj


def encode(obj):
    raw = json.dumps(obj, separators=(",", ":"), allow_nan=False).encode()
    require(len(raw) <= LIMIT)
    return raw


def decode(raw):
    def unique(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs))
        return result

    require(0 < len(raw) <= LIMIT)
    obj = json.loads(raw.decode("utf-8"), object_pairs_hook=unique,
                     parse_constant=lambda _: require(False))
    require(isinstance(obj, dict))
    return obj


def private(fd, output=False):
    require(fd >= 3)
    info = os.fstat(fd)
    require(info.st_uid == os.geteuid() and not info.st_mode & 0o077)
    require(stat.S_ISFIFO(info.st_mode) or
            (stat.S_ISREG(info.st_mode) and info.st_nlink <= 1 and
             (not output or info.st_size == 0)))


def read_fd(fd):
    private(fd)
    with os.fdopen(os.dup(fd), "rb") as stream:
        return decode(stream.read(LIMIT + 1))


def write_fd(fd, obj):
    private(fd, True)
    with os.fdopen(os.dup(fd), "wb") as stream:
        stream.write(encode(obj))


def fresh(value, maximum):
    delta = dt.datetime.fromisoformat(value.replace("Z", "+00:00")) - dt.datetime.now(dt.timezone.utc)
    require(0 < delta.total_seconds() <= maximum + 5)


def origin(value):
    require(value.isascii() and not any(ord(c) <= 32 or ord(c) == 127 or c == chr(92) for c in value))
    url = urlsplit(value)
    require(url.hostname and url.username is None and url.password is None and
            value == "https://" + url.netloc and url.port != 0)
    return value


def handle(kind, data, host):
    validate(kind, data)
    require(data["op_origin"] == host)
    login = kind == "OpInitiatorHandle"
    key = data["init_secret" if login else "session_secret"]
    require(base64.urlsafe_b64encode(base64.urlsafe_b64decode(key + "=")).decode() == key + "=")
    fresh(data["expires_at"], 300 if login else 28800)
    return data


def bearer(data):
    # Private transport convention: one base64url-encoded D2 v1 handle.
    return base64.urlsafe_b64encode(encode(data)).rstrip(b"=").decode()


class Operator:
    def __init__(self, args):
        self.host = origin(args.op_origin)
        self.scope = {"kind": "OP_DEPLOYMENT", "deployment_id": args.deployment}
        self.session = None
        if hasattr(args, "session_fd"):
            self.session = handle("OpSessionHandle", read_fd(args.session_fd), self.host)

    def call(self, name, payload, init=None):
        body = validate(name + "Request", dict(request_id=secrets.token_hex(16), scope=self.scope,
                        input=payload, idempotency_key=secrets.token_hex(16)))
        headers = {"Content-Type": "application/json", "X-Contract-Manifest": "2",
                   "Cache-Control": "no-store"}
        if self.session:
            headers["Authorization"] = "OpSession " + bearer(self.session)
            if init:
                headers["X-OP-Initiator"] = bearer(init)
        elif init:
            headers["Authorization"] = "OpInit " + bearer(init)
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        tls.load_default_certs()
        conn = http.client.HTTPSConnection(urlsplit(self.host).netloc, timeout=15,
                                          context=tls)
        try:
            conn.request("POST", "/v2/op/contracts/" + ROUTES[name], encode(body), headers)
            response = conn.getresponse()
            require(response.status == 200 and not response.getheader("Content-Encoding"))
            reply = validate(name + "Result", decode(response.read(LIMIT + 1)))
            require(reply["request_id"] == body["request_id"])
            return reply["result"]
        finally:
            conn.close()

    def current(self):
        row = self.call("OpSessionRead", {})
        require(row["session_id"] == self.session["session_id"] and
                row["state"] == row["principal_state"] == row["factor_state"] == "ACTIVE")
        fresh(row["expires_at"], 28800)
        return row

    def run(self, args):
        if hasattr(args, "out_fd"):
            private(args.out_fd, True)
        if args.group == "session":
            row = self.current()
            if args.step == "read":
                print(json.dumps({k: row[k] for k in ("state", "version", "roles", "expires_at")}))
                return
            saved = self.call("OpSessionRevoke", {"session_id": row["session_id"],
                                                 "expected_version": row["version"]})
            require(saved["session_id"] == row["session_id"] and saved["version"] > row["version"])
            print("REVOKED")
            return

        binding = None
        if args.group == "proof":
            binding = validate("ActionBinding", read_fd(args.binding_fd))
            roles = self.current()["roles"]
            if binding["action"] in ("OpJitDecide", "OpJitRevoke"):
                require("AUTHORIZER" in roles and binding["phase"] ==
                        {"OpJitDecide": "JIT_DECIDE", "OpJitRevoke": "JIT_REVOKE"}[binding["action"]])
            else:
                require("REQUESTER" in roles)
                if binding["action"] == "OpJitRequest":
                    require(binding["phase"] == "JIT_REQUEST")
            # A proof is not a decision. Only the OP service resolves the two principals.
        if args.step == "begin":
            provider = origin(args.provider_origin)
            require(provider != self.host)
            result = self.call("OpChallengeBegin", dict(provider_id=args.provider,
                purpose="STEP_UP" if binding else "LOGIN", action_binding=binding,
                roster_id=None if binding else args.roster))
            url = result["authorize_url"]
            require(url.startswith(provider + "/") and url.isascii() and
                    all(32 < ord(c) < 127 and c != chr(92) for c in url) and
                    result["init_secret"] not in url)
            init = {k: result[k] for k in ("challenge_id", "init_secret", "expires_at")}
            init.update(version=1, op_origin=self.host)
            write_fd(args.out_fd, handle("OpInitiatorHandle", init, self.host))
            print(url)
            return

        init = handle("OpInitiatorHandle", read_fd(args.init_fd), self.host)
        payload = {"challenge_id": init["challenge_id"]}
        if binding:
            proof = self.call("OpProofEstablish", payload, init)
            require(proof["action_binding"] == binding)
            fresh(proof["expires_at"], 120)
            write_fd(args.out_fd, proof)
            print("PROOF_ACTIVE")
            return
        result = self.call("OpSessionEstablish", payload, init)
        if result["state"] != "ISSUED":
            print(result["state"])
            return 2
        session = {k: result[k] for k in ("session_id", "session_secret", "expires_at")}
        session.update(version=1, op_origin=self.host)
        write_fd(args.out_fd, handle("OpSessionHandle", session, self.host))
        print("ISSUED")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--op-origin", required=True)
    parser.add_argument("--deployment", required=True)
    groups = parser.add_subparsers(dest="group", required=True)
    for group in ("login", "session", "proof"):
        commands = groups.add_parser(group).add_subparsers(dest="step", required=True)
        for step in (("read", "revoke") if group == "session" else ("begin", "complete")):
            sub = commands.add_parser(step, allow_abbrev=False)
            if group != "login":
                sub.add_argument("--session-fd", type=int, required=True)
            if group == "proof":
                sub.add_argument("--binding-fd", type=int, required=True)
            if group != "session":
                sub.add_argument("--out-fd", type=int, required=True)
            if step == "begin":
                sub.add_argument("--provider", required=True)
                sub.add_argument("--provider-origin", required=True)
                if group == "login":
                    sub.add_argument("--roster", required=True)
            if step == "complete":
                sub.add_argument("--init-fd", type=int, required=True)
    args = parser.parse_args(argv)
    return Operator(args).run(args)


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except Exception:
        sys.exit("OP_AUTH unavailable or invalid response. No automatic retry.")
