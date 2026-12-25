//! The permission nodes, named after the commands as in `SimpleScore`.

use soulshale_plugin::prelude::*;

pub const HELP: &str = "soulboard.command.help";
pub const TOGGLE: &str = "soulboard.command.toggle";
pub const TOGGLE_OTHER: &str = "soulboard.command.toggle.other";
pub const FORCE: &str = "soulboard.command.force";
pub const FORCE_OTHER: &str = "soulboard.command.force.other";
pub const INFO: &str = "soulboard.command.info";
pub const INFO_OTHER: &str = "soulboard.command.info.other";
pub const RELOAD: &str = "soulboard.command.reload";

pub fn register<P: Send + 'static, M: soulshale_plugin::Mode<P>>(
    load: &mut Load<P, M>,
) -> Result<()> {
    for node in [HELP, TOGGLE] {
        load.permission(node, PermissionDefault::True)?;
    }
    for node in [TOGGLE_OTHER, FORCE, FORCE_OTHER, INFO, INFO_OTHER, RELOAD] {
        load.permission(node, PermissionDefault::Op)?;
    }
    Ok(())
}
