use genezis_runtime::command_dispatch::execution::ScopedReadView;
fn denied(view: &ScopedReadView<'_>) { view.direct_send("synthetic-external-target"); }
fn main() {}
