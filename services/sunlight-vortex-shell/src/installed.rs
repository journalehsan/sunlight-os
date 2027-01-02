//! Owned launcher projection of the borrowed SunApp snapshot.
//! Only the shell holds this generation. Never retain a filesystem borrow.
use crate::{catalog, sun_exec};
use std::sync::Arc;
use sunlight_libc::sunapp_catalog::{self, ApplicationType, Entry, Scope};
use sunlight_ui::image::RgbaImage;

pub const CAP: usize = sunlight_libc::sunapp_presentation::MAX_CACHED_PRESENTATIONS;
pub type Snapshot = Arc<[Installed]>;
pub struct Installed {
    pub id: String,
    pub name: String,
    pub path: String,
    pub icon: Option<Arc<RgbaImage>>,
}

fn eligible(e: &Entry<'_>) -> bool {
    // Mirror the current SunExec entry points. Discovery cannot expand them.
    if (e.runtime == sun_exec::RuntimeKind::Helios && e.scope == Scope::User)
        || (e.runtime == sun_exec::RuntimeKind::Windows
            && e.application_type != ApplicationType::Terminal)
        || !e.launchable
        || !matches!(
            e.application_type,
            ApplicationType::Graphical | ApplicationType::Terminal
        )
        || e.runtime == sun_exec::RuntimeKind::Chronos
        || e.id.starts_with("org.sun.test.")
        || catalog::resolve(e.id).is_some()
        || catalog::resolve(e.bundle_path).is_some()
        || catalog::APPS.iter().any(|a| a.path == e.entrypoint)
    {
        return false;
    }
    // Keep internal probes private. A user bundle cannot claim a registered system ID.
    !sun_exec::application_registry().iter().any(|r| {
        let reserved = r.canonical_id() == e.id || r.aliases().iter().any(|a| a.value() == e.id);
        (e.scope == Scope::User && reserved)
            || (r.canonical_id().starts_with("elf-") && r.executable() == e.bundle_path.as_bytes())
    })
}

fn project(entries: &[Entry<'_>]) -> Option<Vec<Installed>> {
    let mut chosen: Vec<&Entry<'_>> = Vec::new();
    for e in entries.iter().filter(|e| eligible(e)) {
        let index = match chosen.binary_search_by_key(&e.id, |a| a.id) {
            Ok(i) => {
                let rank = |a: &Entry<'_>| a.scope == Scope::User;
                if (rank(e), e.bundle_path) < (rank(chosen[i]), chosen[i].bundle_path) {
                    chosen[i] = e;
                }
                continue;
            }
            Err(i) => i,
        };
        if chosen.len() == CAP {
            return None;
        }
        chosen.insert(index, e);
    }
    Some(
        chosen
            .into_iter()
            .map(|e| Installed {
                id: e.id.into(),
                name: e.name.into(),
                path: e.bundle_path.into(),
                icon: None,
            })
            .collect(),
    )
}

pub fn refresh(previous: &[Installed]) -> Option<Snapshot> {
    let mut next = sunapp_catalog::with_snapshot(sunlight_libc::getuid(), project)??;
    // A malformed replacement still on disk is not an uninstall.
    for old in previous {
        if !next
            .iter()
            .any(|a| a.path == old.path || (a.id == old.id && a.path.starts_with("/Applications/")))
            && !matches!(
                sunlight_libc::stat(old.path.as_bytes()),
                Err(sunlight_libc::Errno::NoEntry)
            )
        {
            return None;
        }
    }
    for a in &mut next {
        let (p, image) = crate::desktop_sunapp(&a.path)?;
        if p.id != a.id {
            return None;
        }
        a.icon = image;
    }
    Some(next.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(id: &str) -> Entry<'_> {
        Entry {
            id,
            name: "Fixture",
            version: Some("1"),
            description: None,
            scope: Scope::System,
            bundle_path: "/Applications/Fixture.sunapp",
            entrypoint: "Program/fixture",
            managed_windows: false,
            runtime: sun_exec::RuntimeKind::Native,
            application_type: ApplicationType::Graphical,
            icon: None,
            launchable: true,
        }
    }

    #[test]
    fn refresh_stress() {
        let ids: Vec<_> = (0..250).map(|i| format!("org.example.app{i:03}")).collect();
        let mut entries: Vec<_> = ids.iter().map(|id| fixture(id)).collect();
        for n in [50, CAP, CAP + 1, 100, 250] {
            assert_eq!(project(&entries[..n]).is_some(), n <= CAP);
        }
        entries.truncate(50);
        let mut user = entries[0];
        user.scope = Scope::User;
        user.bundle_path = "/home/example/Applications/Fixture.sunapp";
        entries.extend([
            user,
            fixture("org.sunlight.helios.btop"),
            fixture("files"),
            fixture("term"),
            fixture("org.sunlight.sunlight-scene"),
        ]);
        let mut seed = 0x5eed_u32;
        let start = std::time::Instant::now();
        for cycle in 0..1000 {
            for i in (1..entries.len()).rev() {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                entries.swap(i, seed as usize % (i + 1));
            }
            let apps = project(&entries).unwrap();
            assert_eq!(apps.len(), 50);
            assert_eq!(apps[0].path, "/Applications/Fixture.sunapp");
            for (a, id) in apps.iter().zip(&ids) {
                assert_eq!(&a.id, id);
            }
            let mut next = fixture("org.example.new");
            next.version = Some("2");
            next.name = "Updated";
            assert_eq!(project(&[next, next]).unwrap()[0].name, "Updated");
            assert!(project(&[]).unwrap().is_empty(), "{cycle}");
        }
        println!(
            "1000 shuffled refresh/update/remove cycles (seed 0x5eed): {:?}",
            start.elapsed()
        );
    }
    #[test]
    fn only_launcher_kinds() {
        let mut a = fixture("org.example.demo");
        for kind in [ApplicationType::Background, ApplicationType::Unknown] {
            a.application_type = kind;
            assert!(!eligible(&a));
        }
        a.application_type = ApplicationType::Terminal;
        assert!(eligible(&a));
        a.runtime = sun_exec::RuntimeKind::Windows;
        assert!(eligible(&a));
        a.application_type = ApplicationType::Graphical;
        assert!(!eligible(&a));
        a.runtime = sun_exec::RuntimeKind::Helios;
        a.scope = Scope::User;
        assert!(!eligible(&a));
        a.scope = Scope::System;
        assert!(eligible(&a));
        a.launchable = false;
        assert!(!eligible(&a));
    }
    #[test]
    fn one_fixture_reaches_both_launchers() {
        use crate::{search_palette::*, start_menu::*};
        let snapshot: Snapshot = project(&[fixture("org.example.fixture")]).unwrap().into();
        let mut start = StartMenuState::new();
        start.installed = snapshot.clone();
        start.open_menu();
        let mut search = SearchPaletteState::new();
        search.replace_installed(snapshot);
        search.open();
        for c in "fixture".chars() {
            start.handle_event(sunlight_ui::Event::Key(c), 1280, 800, &[], 0);
            search.handle_event(sunlight_ui::Event::Key(c), 1280, 800);
        }
        let (_, a) = start.handle_event(sunlight_ui::Event::Key('\n'), 1280, 800, &[], 1);
        assert!(matches!(a, StartMenuAction::Installed(0)));
        let (_, a) = search.handle_event(sunlight_ui::Event::Key('\n'), 1280, 800);
        assert_eq!(a, SearchPaletteAction::Installed(0));
    }
}
