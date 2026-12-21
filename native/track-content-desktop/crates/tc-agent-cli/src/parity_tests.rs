#[test]
fn unified_r1_r4_ssot_registry_parity_contract() {
    let entries = crate::agent_registry::registry();
    let count_family = |prefix: &str| -> usize {
        let matching: Vec<_> = entries
            .iter()
            .filter(|entry| entry.id.starts_with(prefix))
            .collect();
        for entry in &matching {
            assert_eq!(
                entry.ui_rpc_equivalents.len(),
                1,
                "1:1 RPC parity expected for {}",
                entry.id
            );
            if let Some(schema_id) = entry.schema_id.as_deref() {
                assert!(
                    crate::agent_cli::schemas::find(schema_id).is_ok(),
                    "schema {} missing for {}",
                    schema_id,
                    entry.id
                );
            }
        }
        matching.len()
    };

    let niche_forge = count_family("cli.niche_forge.");
    let channel_plan = count_family("cli.channel_plan.");
    let active_planner = count_family("cli.active_planner.");
    let autopilot = count_family("cli.autopilot.");

    assert_eq!(niche_forge, 13);
    assert_eq!(channel_plan, 13);
    assert_eq!(active_planner, 21);
    assert_eq!(autopilot, 10);
    assert_eq!(niche_forge + channel_plan + active_planner + autopilot, 57);
}
