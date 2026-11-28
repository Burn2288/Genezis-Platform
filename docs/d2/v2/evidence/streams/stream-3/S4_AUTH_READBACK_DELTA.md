# S4 auth readback delta

Reviewed S4 65ccb76a928738f31558a12181cdd0e767d96e43 §12. Lines57 and157 still describe enrollment ISSUED while chief1314c17 CE-R1-02 and §12 line35 select PENDING. Required S4 editorial replacement is ENROLLMENT PENDING/VERIFIED/EXPIRED/REVOKED in both status table and final integration note. ISSUED remains the permit state. This is an exact neighbor-file delta, not an alternate stored state in S3.

§12 lines61–63 require terminal EXPIRED/REVOKED proof to retain exact prior LOCAL_MUTATION/EXTERNAL_OPERATION binding. S3 schemas/status fixtures are being synchronized to preserve XOR with retained references, and unbound expiry/revocation stays explicitly UNBOUND with no references.

The published S4 contract describes bounded trusted adapter receipts but does not alone provide the browser network exchange for WebAuthn public options and raw response submission. S3 will name a typed ceremony branch/interface and its verification/receipt path, including raw-response byte limits and RP/origin/challenge/UV verification. Required S4 delta is to reference that canonical route and fields, without suggesting browser can manufacture an opaque verified receipt.
