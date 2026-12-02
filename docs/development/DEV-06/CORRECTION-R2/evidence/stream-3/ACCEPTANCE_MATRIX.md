# A2-02 addressed production test map

| Case | Independent production-path control |
|---|---|
| T01 | actual A/E1 prepare including ordinary and nested recovery; explicit revoke1→2; retired1 refusal |
| T02 | independently valid B preflight; existing A port rejects B as RestartRequired; S5 proves zero B opens |
| T03 | after T02, revoke2→1 still denies; expected-current1 operation denies; later2→3 succeeds, proving current2 retained |
| T04 | independent missing-B variant verified; existing A port rejects it before B access; same retired-history controls remain |
| T05 | normal A/E2 prepare succeeds after both failed B attempts; no resolver-reset success is substituted |
| T06 | same-port31s cache hit, reload after original61s with no extension; ordinary version2 and separate version1; mandatory file-open trace |
| T07 | both recovery fields nested, recovery version2 separate; retired1 and2 denied after2→3; actual reload covers both dependency kinds |
| T08 | remaining dependency ports unavailable, complete_startup refuses, higher-version STATIC root change rejects, unavailable CAS/audit publishes nothing |

A2-02 actual acceptance NOT EXECUTED by S3: isolated installed custody/readonly
A/B setup and mandatory phase trace are assigned to S5. Current baseline is the
unfixed subject; actual success must be judged on Chief's composed S1/S4 source.
Local compilation and unchanged resolver component checks are not an audit verdict.
The prior F01 test remains unchanged, as do all production SecretResolver files.
