//! Additional FT restrictions on browser contracts and signing intents.
//! Read the locked settings every time, including after intent preparation.
use super::PlatformDefaults;
use crate::core_ops::{rule_editor, spaces};

impl PlatformDefaults {
    /// Does not grant capabilities, override quotas or change running services.
    pub(crate) fn check_module(&self, command_id: &str) -> Result<(), &'static str> {
        // Safety operations must still reach their normal authorization checks.
        if !self.rules_enabled
            && rule_editor::is_dev34_rule_editor_contract(command_id)
            && command_id != "CR-09.rule.disable.v1"
        {
            return Err("FT_RULES_DISABLED");
        }
        if !self.spaces_enabled
            && spaces::is_dev31_spaces_contract(command_id)
            && !matches!(command_id, "CR-08.grant.revoke.v1" | "CR-08.grant.expire.v1")
        {
            return Err("FT_SPACES_DISABLED");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_module_switches_preserve_safety_and_other_contracts() {
        let mut defaults = PlatformDefaults::default();
        for (rules, spaces) in [(true, true), (false, true), (true, false), (false, false)] {
            defaults.rules_enabled = rules;
            defaults.spaces_enabled = spaces;
            for id in [
                "CR-09.rule.list.v1",
                "CR-09.rule.draft.save.v1",
                "CR-09.rule.preview.v1",
                "CR-09.rule.publish.v1",
                "CR-09.rule.rollback.v1",
                "CR-09.rule.projection.v1",
            ] {
                assert_eq!(defaults.check_module(id).is_ok(), rules, "{id}");
            }
            for id in [
                "CR-01.initial_spaces.publish.v1",
                "CR-01.initial_spaces.read.v1",
                "CR-03.spaces.list.v1",
                "CR-03.spaces.interest.v1",
                "CR-03.spaces.projection.v1",
                "CR-08.grant.grant.v1",
                "CR-08.grant.read.v1",
                "CR-08.grant.list.v1",
            ] {
                assert_eq!(defaults.check_module(id).is_ok(), spaces, "{id}");
            }
            for id in [
                "CR-09.rule.disable.v1",
                "CR-08.grant.revoke.v1",
                "CR-08.grant.expire.v1",
                "CR-08.restriction.apply.v1",
                "FT.platform.admin.v1",
            ] {
                assert_eq!(defaults.check_module(id), Ok(()), "{id}");
            }
        }
    }
}
