# S2 implementation coordination — approved d2fb5360

Work in progress; this early exact-name notice is not compile/test PASS. Source owner S2, no peer files edited. Base approved Chief d2fb5360ed9ff16f5e5b8b683d17f74fcb0c31ab, own proposal retained by merge.

S2 consumes the approved free functions `execution::validate_input`, async `execution::execute`, `policy::admit`; `RegistrySnapshot::lookup(&Arc<_>, &CommandKey)`; descriptor-owned binding, no per-child routing. Dispatcher owns an optional pinned Arc snapshot; public `Dispatcher::unavailable()` contains none and `dispatch` always uses `PolicySource::unavailable()`. Private composition may supply snapshot, but public callers cannot inject source or ports.

Proposed concrete shared getters needed for routine alignment: `CheckedOutput::into_wire(self)->Vec<u8>`; `CheckedOutput::commit_knowledge(&self)->CommitKnowledge`; `ExecutionError::kind()` + `commit_knowledge()`; `PolicyError::kind()` or finite enum classification; `ExecutionPorts::read_only()`; S3 fixture source and S4 registration factory names to align on actual peers immediately. If peer publishes a different spelling, S2 adapts its own imports, not peer files.

DispatchRequest::new(key:CommandKey, wire:Vec<u8>); wire is private and Debug redacted. Dispatcher bounds raw bytes before lookup, selected input validation then admission then execution. Trace stores fixed milestones only, bounded by finite enum state count, no payload strings. DispatchError exposes fixed safe code and commit knowledge; lookup-specific distinctions available only closed isolated diagnostic facade. No source or context is serialized.

Public isolated facade exists only cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")); consumes closed scenario, fixed compiled registration set and read-only or accepted DEV08 connection ports. It invokes the SAME core pipeline. Exact facade spelling and peer signatures will be updated once actual implementations publish. Product API creates no fixture source/connection. Tests added only behind dev09_real_qualification plus isolated gate to preserve inherited default inventories.
