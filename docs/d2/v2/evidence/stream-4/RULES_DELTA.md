# Current S3 correction delta

CE-R1-EVAL-01 dcf8551: compute-only durable E1 hold, bounded evaluation, whole action/event plan E2 commit, uncertain crash burns max compute and closes key. §13 is exact normative algorithm.

AF-RECEIVE-SLIDING-2 replaces fixed buckets/provider-eventtime: receive-time rolling10s; provider message identity (binding_epoch,chat_id,message_id), edits/redelivery no count; durable per-resource ingress sequence/cursor, first_received_at; WindowItem timestamp deque and transactional window/fact/suppression. Three at9.9s plus three at10.1s is flood. S3 must implement fields/constraints/writers listed in §13.
