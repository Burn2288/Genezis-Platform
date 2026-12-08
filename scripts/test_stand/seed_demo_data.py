#!/usr/bin/env python3
"""STAND-01 idempotent synthetic demo data seeder (stdlib-only Python 3.10+).

Interacts strictly through standard loopback HTTP `/v2/testing/synthetic-entry`
and `/v2/contracts/*` endpoints with CookieJar + X-CSRF-Token + Origin headers.
Zero DB/auth bypass, zero real user PII, and zero secrets/cookies in output.
"""

import argparse
import http.cookiejar
import json
from pathlib import Path
import sys
import urllib.error
import urllib.parse
import urllib.request
import uuid

DEMO_TICKET_TITLE = 'Demo: Check starter spaces access'
DEMO_TICKET_BODY = 'Synthetic demo ticket created by STAND-01 seeder.'
DEMO_PUBLIC_REPLY = 'Public moderator reply: starter spaces are configured for comm-alpha.'
DEMO_INTERNAL_NOTE = 'Internal team note: visible only to support team members.'
DEMO_RULE_ID = 'rule-stand01-demo-draft'


def rand_id(prefix):
    return f'{prefix}-{uuid.uuid4().hex[:12]}'


class PersonaClient:
    """Isolated cookie-backed HTTP client for a single synthetic persona."""

    def __init__(self, base_url):
        self.base_url = base_url.rstrip('/')
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.jar))
        self.tenant_id = 'proj-alpha'
        self.resource_id = 'res-alpha-1'

    def _csrf_token(self):
        for cookie in self.jar:
            if cookie.name == 'genezis_csrf' and cookie.value:
                return urllib.parse.unquote(cookie.value)
        return None

    def _post_json(self, path, payload, extra_headers=None, timeout=20):
        data = json.dumps(payload).encode('utf-8')
        headers = {
            'Content-Type': 'application/json',
            'Origin': self.base_url,
            'Referer': self.base_url + '/app/',
        }
        if extra_headers:
            headers.update(extra_headers)
        req = urllib.request.Request(
            f'{self.base_url}{path}',
            data=data,
            headers=headers,
            method='POST',
        )
        try:
            with self.opener.open(req, timeout=timeout) as resp:
                raw = resp.read().decode('utf-8', errors='replace')
                parsed = json.loads(raw) if raw.strip() else {}
                return resp.status, parsed
        except urllib.error.HTTPError as err:
            raw = err.read().decode('utf-8', errors='replace')
            try:
                parsed = json.loads(raw) if raw.strip() else {}
            except ValueError:
                parsed = {'raw_error': err.reason}
            return err.code, parsed

    def login_persona(self, persona):
        status, entry = self._post_json('/v2/testing/synthetic-entry', {'persona': persona})
        if status != 200 or not isinstance(entry, dict) or not entry.get('launch_context'):
            raise RuntimeError(f'step=synthetic_entry persona={persona} status={status}')

        self.tenant_id = entry.get('default_tenant_id') or 'proj-alpha'
        self.resource_id = entry.get('resource_id') or 'res-alpha-1'
        est_payload = {
            'request_id': rand_id('seed-est'),
            'scope': {'kind': 'TENANT', 'tenant_id': self.tenant_id},
            'input': {
                'launch_context': entry['launch_context'],
                'bot_id': entry['bot_id'],
                'resource_id': self.resource_id,
            },
            'idempotency_key': rand_id('idem-est'),
            'expected_version': 1,
        }
        est_status, est_body = self._post_json(
            '/v2/contracts/CR-02.session.establish.v1',
            est_payload,
            extra_headers={'X-Contract-Manifest': '2'},
        )
        if est_status != 200 or not est_body.get('result', {}).get('session_id'):
            raise RuntimeError(f'step=session_establish persona={persona} status={est_status}')

    def call_contract(self, child_id, body, mutation=True):
        headers = {'X-Contract-Manifest': '2'}
        if mutation:
            csrf = self._csrf_token()
            if not csrf:
                raise RuntimeError(f'step=csrf_cookie_missing child_id={child_id} status=0')
            headers['X-CSRF-Token'] = csrf
        return self._post_json(
            f'/v2/contracts/{child_id}',
            body,
            extra_headers=headers,
        )


def seed_member_demo(base_url):
    client = PersonaClient(base_url)
    client.login_persona('member')

    # Check if demo ticket already exists before creating (idempotent even with --force).
    list_status, list_body = client.call_contract(
        'CR-11.ticket.list.v1',
        {
            'request_id': rand_id('seed-list-my'),
            'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
            'input': {'view': 'MY', 'community_id': 'comm-alpha'},
        },
        mutation=False,
    )
    if list_status != 200:
        raise RuntimeError(f'step=member_ticket_list status={list_status}')

    existing_tickets = list_body.get('result', {}).get('tickets', [])
    demo_ticket = next(
        (t for t in existing_tickets if t.get('subject_title') == DEMO_TICKET_TITLE),
        None,
    )
    if demo_ticket is None:
        create_status, create_body = client.call_contract(
            'CR-11.ticket.create.v1',
            {
                'request_id': rand_id('seed-tkt-create'),
                'idempotency_key': 'idem-stand01-demo-ticket-1',
                'expected_version': 1,
                'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
                'input': {
                    'community_id': 'comm-alpha',
                    'kind': 'GENERAL',
                    'subject_title': DEMO_TICKET_TITLE,
                    'body': DEMO_TICKET_BODY,
                },
            },
            mutation=True,
        )
        if create_status != 200:
            raise RuntimeError(f'step=member_ticket_create status={create_status}')
        demo_ticket = create_body.get('result', {}).get('ticket')
    if not isinstance(demo_ticket, dict) or not demo_ticket.get('ticket_id'):
        raise RuntimeError('step=member_ticket_id_missing status=200')

    # Create opt-in private voluntary profile (ignore 409 if already exists).
    prof_status, _prof_body = client.call_contract(
        'CR-15.profile.create.v1',
        {
            'request_id': rand_id('seed-prof-create'),
            'idempotency_key': 'idem-stand01-demo-profile-1',
            'expected_version': 1,
            'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
            'input': {
                'notice_version': 'v1',
                'opt_in': True,
                'display_name': 'Synthetic Member Demo',
                'bio': 'Opt-in private demo profile seeded by STAND-01.',
            },
        },
        mutation=True,
    )
    if prof_status not in (200, 409):
        raise RuntimeError(f'step=member_profile_create status={prof_status}')

    return demo_ticket['ticket_id'], (prof_status in (200, 409))


def seed_moderator_triage(base_url, ticket_id):
    client = PersonaClient(base_url)
    client.login_persona('moderator')

    list_status, list_body = client.call_contract(
        'CR-11.ticket.list.v1',
        {
            'request_id': rand_id('seed-list-q'),
            'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
            'input': {'view': 'QUEUE', 'community_id': 'comm-alpha'},
        },
        mutation=False,
    )
    if list_status != 200:
        raise RuntimeError(f'step=moderator_ticket_list status={list_status}')

    tickets = list_body.get('result', {}).get('tickets', [])
    ticket = next((t for t in tickets if t.get('ticket_id') == ticket_id), None)
    if ticket is None:
        raise RuntimeError(f'step=moderator_ticket_not_found status=200 ticket_id={ticket_id}')

    version = int(ticket.get('version', 1))
    if not ticket.get('assignee_id'):
        assign_status, assign_body = client.call_contract(
            'CR-11.ticket.assign.v1',
            {
                'request_id': rand_id('seed-assign'),
                'idempotency_key': 'idem-stand01-demo-assign-1',
                'expected_version': version,
                'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
                'input': {
                    'ticket_id': ticket_id,
                    'assignee_id': 'subj-dev25-mod',
                    'reason_code': 'STAND01_DEMO_TRIAGE',
                },
            },
            mutation=True,
        )
        if assign_status != 200:
            raise RuntimeError(f'step=moderator_ticket_assign status={assign_status}')
        ticket = assign_body['result']['ticket']
        version = int(ticket['version'])

    messages = ticket.get('messages', [])
    has_public = any(m.get('visibility') == 'PUBLIC' for m in messages)
    has_internal = any(m.get('visibility') == 'INTERNAL' for m in messages)

    if not has_public:
        pub_status, pub_body = client.call_contract(
            'CR-11.ticket.reply.v1',
            {
                'request_id': rand_id('seed-pub-reply'),
                'idempotency_key': 'idem-stand01-demo-pub-reply-1',
                'expected_version': version,
                'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
                'input': {
                    'ticket_id': ticket_id,
                    'body': DEMO_PUBLIC_REPLY,
                    'visibility': 'PUBLIC',
                },
            },
            mutation=True,
        )
        if pub_status != 200:
            raise RuntimeError(f'step=moderator_public_reply status={pub_status}')
        ticket = pub_body['result']['ticket']
        version = int(ticket['version'])

    if not has_internal:
        int_status, int_body = client.call_contract(
            'CR-11.ticket.reply.v1',
            {
                'request_id': rand_id('seed-int-note'),
                'idempotency_key': 'idem-stand01-demo-int-note-1',
                'expected_version': version,
                'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
                'input': {
                    'ticket_id': ticket_id,
                    'body': DEMO_INTERNAL_NOTE,
                    'visibility': 'INTERNAL',
                },
            },
            mutation=True,
        )
        if int_status != 200:
            raise RuntimeError(f'step=moderator_internal_note status={int_status}')
        version = int(int_body['result']['ticket']['version'])

    return version


def seed_owner_draft_and_verify_projection(base_url, ticket_id):
    client = PersonaClient(base_url)
    client.login_persona('owner')

    rule_status, _rule_body = client.call_contract(
        'CR-09.rule.draft.save.v1',
        {
            'request_id': rand_id('seed-rule-draft'),
            'idempotency_key': 'idem-stand01-demo-rule-1',
            'expected_version': 1,
            'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
            'input': {
                'rule_id': DEMO_RULE_ID,
                'rule_version': 1,
                'write_mode': 'CREATE',
                'rule': {
                    'ruleId': DEMO_RULE_ID,
                    'tenantId': 'proj-alpha',
                    'resourceId': 'res-alpha-1',
                    'version': 1,
                    'enabled': True,
                    'trigger': 'MESSAGE',
                    'predicate': {
                        'op': 'contains',
                        'field': 'event.text',
                        'value': 'promo-demo.invalid',
                    },
                    'actions': [{'type': 'review'}],
                    'limitsVersion': 2,
                    'priority': 60,
                },
            },
        },
        mutation=True,
    )
    if rule_status not in (200, 409):
        raise RuntimeError(f'step=owner_rule_draft_save status={rule_status}')

    proj_status, proj_body = client.call_contract(
        'CR-19.portal.projection.v1',
        {
            'request_id': rand_id('seed-portal-proj'),
            'scope': {'kind': 'TENANT', 'tenant_id': 'proj-alpha'},
            'input': {},
        },
        mutation=False,
    )
    if proj_status != 200:
        raise RuntimeError(f'step=owner_portal_projection status={proj_status}')

    proj_tickets = proj_body.get('result', {}).get('tickets', [])
    if not any(t.get('ticket_id') == ticket_id for t in proj_tickets):
        raise RuntimeError('step=owner_portal_projection_ticket_missing status=200')
    return True


def main():
    parser = argparse.ArgumentParser(description='STAND-01 synthetic demo data seeder')
    parser.add_argument('--base-url', default='http://127.0.0.1:8080', help='Core base URL')
    parser.add_argument('--marker', required=True, help='Path to idempotent seed marker JSON')
    parser.add_argument('--force', action='store_true', help='Re-run seeder even if marker exists')
    args = parser.parse_args()

    marker_path = Path(args.marker)
    if marker_path.is_file() and not args.force:
        print('STAND01_DEMO_ALREADY_SEEDED=true')
        return 0

    ticket_id, profile_ok = seed_member_demo(args.base_url)
    ticket_version = seed_moderator_triage(args.base_url, ticket_id)
    projection_ok = seed_owner_draft_and_verify_projection(args.base_url, ticket_id)

    marker_path.parent.mkdir(parents=True, exist_ok=True)
    marker_payload = {
        'seeded': True,
        'demo_ticket_id': ticket_id,
        'demo_ticket_title': DEMO_TICKET_TITLE,
        'demo_ticket_version': ticket_version,
        'member_profile_seeded': profile_ok,
        'demo_rule_id': DEMO_RULE_ID,
        'portal_projection_ok': projection_ok,
    }
    marker_path.write_text(
        json.dumps(marker_payload, indent=2) + '\n',
        encoding='utf-8',
        newline='\n',
    )
    print(f'STAND01_DEMO_SEEDED=PASS ticket_id={ticket_id} version={ticket_version}')
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except Exception as exc:
        print(f'SEED_DEMO_DATA_ERROR: {type(exc).__name__}: {exc}', file=sys.stderr)
        sys.exit(1)
