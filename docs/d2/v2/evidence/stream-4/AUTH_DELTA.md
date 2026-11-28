# Current auth integration delta — S3 a1213d1

This replaces the earlier four-route proposal. Public additions exactly CR-02.bootstrap.session.establish.v1, CR-14.bootstrap.admit.v1, CR-14.assurance.recovery.authorization.read.v1. Matrix122 = baseline119 + these3; other5 nonauth additions remain S3 integration for canonical127.

Internal nomination/control-review signed receipts feed bootstrap.admit; no four new public bootstrap endpoints. Restricted GLOBAL_OWNER session from trusted provider receipt; public selector GLOBAL_OWNER{} and server AuthorityScope GLOBAL_OWNER{owner_subject_id}. Permit ISSUED one-use only FIRST_FACTOR. Existing enrollment.begin discriminant FIRST_FACTOR{bootstrap_permit_id}/ADDITIONAL{proof selector}/RECOVERY{recovery_authorization_id}; FactorEnrollment PENDING→VERIFIED/EXPIRED/REVOKED. Recovery authorization is separate durable one-use record after two independent reviews.

StepUpProof LOCAL_MUTATION{mutation_receipt_id} XOR EXTERNAL_OPERATION{operation_id}; Operation carries receipt link. Local publish proof bind+receipt+policy CAS atomic; no external Operation. Project activation existing coordinator requires fresh first-factor proof after control admission. No enrollment proof cycle.
