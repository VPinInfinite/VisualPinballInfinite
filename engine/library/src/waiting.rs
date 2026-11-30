//! A table's page made before its table file. Files dropped for a game VPS knows that the library
//! has no table of go in named for the game as VPS names it (`Name (Maker Year)`), and the app
//! shows a page for the game waiting for its table. A table file of the game added later joins the
//! page: the files named for the page take the table's name — beside the table its backglass, POV,
//! settings, physics, script and their numbered versions, its own media and pictures folders, and
//! the front ends' media named for it (`rename::listing`). Where the table brought its own under a
//! name, the page's is kept beside it: a POV, settings or physics file as another version of the
//! table's (`versions`), a backglass numbered as VPin Studio numbers its versions, a front end's
//! media as the front end numbers its others. Ours.

use std::path::{Path, PathBuf};

use crate::plan::Layout;

/// What a page joined by its table did: each file or folder moved, from and to.
#[derive(Debug, Default)]
pub struct Joined {
    pub moved: Vec<(PathBuf, PathBuf)>,
}

/// The kinds of file kept in versions, one file each (a POV, settings, physics), by their endings.
const VERSIONED: [&str; 3] = ["pov", "ini", "vpp"];

fn stem_of(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `name` with a number after it as its place numbers them: beside a table `Name (2)`, in PinUP
/// Popper's media folders `Name02`, in PinballX's and PinballY's `Name 2`.
fn numbered(dir: &Path, stem: &str, ext: Option<&str>, popper: bool, beside_table: bool) -> PathBuf {
    let named = |n: u32| {
        let stem = if beside_table {
            format!("{stem} ({n})")
        } else if popper {
            format!("{stem}{n:02}")
        } else {
            format!("{stem} {n}")
        };
        dir.join(match ext {
            Some(e) => format!("{stem}.{e}"),
            None => stem,
        })
    };
    (1..).map(named).find(|p| !p.exists()).unwrap_or_else(|| named(0))
}

/// A file moved, its folder made first; done remembered to put back.
fn move_one(from: &Path, to: &Path, done: &mut Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::rename(from, to).map_err(|e| format!("{} couldn't take its table's name ({e}); if a game or PinUP Popper is running, close it first", from.display()))?;
    done.push((from.to_path_buf(), to.to_path_buf()));
    Ok(())
}

/// Everything moved put back, the last first.
fn put_back(done: &[(PathBuf, PathBuf)]) {
    for (from, to) in done.iter().rev() {
        let _ = std::fs::rename(to, from);
    }
}

/// The page at `page` (the table file it waited for, not there) joined by the table file `table`,
/// put in place already: the page's files given the table's name, those whose name the table's own
/// took kept beside them. Nothing's left half done: a move that fails puts back those before it.
pub fn join(layout: &Layout, page: &Path, table: &Path) -> Result<Joined, String> {
    let (from, to) = (stem_of(page), stem_of(table));
    let page_dir = page.parent().ok_or("The page has no folder.")?.to_path_buf();
    let table_dir = table.parent().ok_or("The table has no folder.")?.to_path_buf();
    let plan = crate::rename::listing(layout, page, &to)?;
    let pop_media = crate::installed::pop_media(layout);
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    let result = (|| -> Result<(), String> {
        // the versions kept of its POV, settings and physics: the table's, where the table has none
        for ext in VERSIONED {
            let (place, now) = (page_dir.join(format!("{from}.{ext}")), table_dir.join(format!("{to}.{ext}")));
            let (Some(kept), Some(theirs)) = (crate::versions::kept_folder(&place), crate::versions::kept_folder(&now)) else { continue };
            if !kept.is_dir() || theirs.exists() {
                continue;
            }
            move_one(&kept, &theirs, &mut done)?;
            for version in std::fs::read_dir(&theirs).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                let file = version.join(format!("{from}.{ext}"));
                if file.is_file() {
                    move_one(&file, &version.join(format!("{to}.{ext}")), &mut done)?;
                }
            }
        }
        for (f, t) in &plan.files {
            // beside the page, beside the table: a table kept in a folder of its own takes them there
            let beside = f.parent() == Some(page_dir.as_path());
            let t = if beside { table_dir.join(t.file_name().unwrap_or_default()) } else { t.clone() };
            if !t.exists() || f.to_string_lossy().eq_ignore_ascii_case(&t.to_string_lossy()) {
                move_one(f, &t, &mut done)?;
                continue;
            }
            if f.is_dir() {
                // its own media or pictures folder, the table's there already: each file into it
                for file in std::fs::read_dir(f).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()) {
                    let name = file.file_name().unwrap_or_default();
                    let into = if t.join(name).exists() { numbered(&t, &stem_of(&file), file.extension().and_then(|e| e.to_str()), false, true) } else { t.join(name) };
                    move_one(&file, &into, &mut done)?;
                }
                let _ = std::fs::remove_dir(f);
                continue;
            }
            let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase());
            if beside && VERSIONED.iter().any(|e| ext.as_deref() == Some(*e)) {
                // the table brought its own: the page's another version of it
                let id = crate::versions::next_ids(&t, 1)[0];
                let kept = crate::versions::kept_folder(&t).ok_or("no folder to keep it beside")?.join(id.to_string()).join(t.file_name().unwrap_or_default());
                move_one(f, &kept, &mut done)?;
                crate::versions::record_kept(&t, id, crate::versions::facts_from(&f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()))?;
                continue;
            }
            let popper = pop_media.as_deref().is_some_and(|m| f.starts_with(m));
            let dir = t.parent().map(Path::to_path_buf).unwrap_or_default();
            let into = numbered(&dir, &to, t.extension().and_then(|e| e.to_str()), popper, beside);
            move_one(f, &into, &mut done)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        put_back(&done);
        return Err(e);
    }
    Ok(Joined { moved: done })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_joined_by_its_table() {
        let root = std::env::temp_dir().join(format!("vpi-page-join-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let layout = Layout::under(&root);
        let tables = layout.tables.clone();
        std::fs::create_dir_all(&tables).unwrap();
        let put = |p: &Path, text: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        // the page's files, named for the game; the table brought its own POV
        put(&tables.join("Fish Tales (Williams 1992).directb2s"), "page backglass");
        put(&tables.join("Fish Tales (Williams 1992).pov"), "page pov");
        put(&tables.join("Fish Tales (Williams 1992) media").join("wheel.png"), "page wheel");
        put(&tables.join("Fish Tales VPW.vpx"), "table");
        put(&tables.join("Fish Tales VPW.pov"), "table pov");
        let page = tables.join("Fish Tales (Williams 1992).vpx");
        let table = tables.join("Fish Tales VPW.vpx");
        let joined = join(&layout, &page, &table).unwrap();
        assert_eq!(std::fs::read_to_string(tables.join("Fish Tales VPW.directb2s")).unwrap(), "page backglass");
        assert_eq!(std::fs::read_to_string(tables.join("Fish Tales VPW media").join("wheel.png")).unwrap(), "page wheel");
        // the table's own POV plays, the page's kept as another version of it
        assert_eq!(std::fs::read_to_string(tables.join("Fish Tales VPW.pov")).unwrap(), "table pov");
        let versions = crate::versions::list(&tables.join("Fish Tales VPW.pov"), crate::versions::Of::Pov);
        assert_eq!(versions.len(), 2, "{versions:?}");
        assert!(!tables.join("Fish Tales (Williams 1992).pov").exists() && !tables.join("Fish Tales (Williams 1992).directb2s").exists());
        assert_eq!(joined.moved.len(), 3, "{:?}", joined.moved);
        let _ = std::fs::remove_dir_all(&root);
    }
}
