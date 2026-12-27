pub fn set_compact_output(_compact: bool) {}

pub fn dispatch(args: &[String]) -> Result<(), String> {
    crate::agent_cli::desktop::dispatch(args)
}
