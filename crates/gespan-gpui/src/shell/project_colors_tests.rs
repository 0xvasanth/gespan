//! Each project's colour is saved with the workspace and distinct from the
//! others', even for paths whose hashed colours collide.
use crate::workspace::Workspace;

#[test]
fn projects_get_distinct_colours_that_survive_a_restart() {
    // These two paths hash to the same colour.
    let site = "/Users/me/work/gespan-site";
    let mobile = "/Users/me/work/mobile";
    let hashed = |p: &str| gespan_core::project_appearance::ProjectAppearance::default().color(p);
    assert_eq!(hashed(site), hashed(mobile));
    let mut state = Workspace::default();
    state.add_project(site);
    state.add_project(mobile);
    let colors = |state: &Workspace| {
        [site, mobile].map(|p| state.project_appearance[p].color.expect("saved"))
    };
    let first = colors(&state);
    assert_ne!(first[0], first[1]);
    assert_eq!(first[0], hashed(site), "the first keeps its own");
    let saved = serde_json::to_string(&state).unwrap();
    let restored = Workspace::restore(Some(&saved), &[], site);
    assert_eq!(colors(&restored), first, "stable across a restart");
}

#[test]
fn a_workspace_saved_before_colours_were_saved_gets_them_on_restore() {
    let saved = serde_json::json!({
        "projects": ["/Users/me/work/gespan-site", "/Users/me/work/mobile", "/Users/me/work/docs"],
        "project": "/Users/me/work/docs",
    })
    .to_string();
    let restored = Workspace::restore(Some(&saved), &[], "/Users/me/work/docs");
    let colors: std::collections::HashSet<u32> = restored
        .projects
        .iter()
        .map(|p| restored.project_appearance[p].color.expect("saved"))
        .collect();
    assert_eq!(colors.len(), 3, "{colors:x?}");
}
