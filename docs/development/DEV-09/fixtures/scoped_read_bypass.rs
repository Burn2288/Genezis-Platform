use genezis_runtime::command_dispatch::execution::ScopedReadView;
fn denied(view: &ScopedReadView<'_>) { view.query_unscoped("foreign-synthetic-scope"); }
fn main() {}
