//! Builds the whole site into a temp directory and checks it as a visitor would see it.
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static N: AtomicUsize = AtomicUsize::new(0);

/// A fresh build in its own directory, so parallel tests do not delete each other's files.
fn build() -> PathBuf {
    let out = std::env::temp_dir().join(format!(
        "dodaitech-website-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&out);
    dodaitech_website::build_site(&Path::new(env!("CARGO_MANIFEST_DIR")).join("static"), &out)
        .expect("build the site");
    out
}

fn html_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).expect("read dir").flatten() {
        let p = e.path();
        if p.is_dir() {
            html_files(&p, found);
        } else if p.extension().is_some_and(|x| x == "html") {
            found.push(p);
        }
    }
}

/// Every value of `attr="…"` in `html`.
fn attr_values<'a>(html: &'a str, attr: &str) -> Vec<&'a str> {
    let needle = format!(" {attr}=\"");
    html.match_indices(&needle)
        .filter_map(|(i, m)| {
            let rest = &html[i + m.len()..];
            rest.find('"').map(|end| &rest[..end])
        })
        .collect()
}

#[test]
fn every_page_exists() {
    let out = build();
    for page in [
        "index.html",
        "design-system/index.html",
        "design-system/charts/index.html",
        "design-system/components/index.html",
        "design-system/showcase/index.html",
        "products/watchfaces/index.html",
        "privacy/index.html",
        "dodai.css",
        "charts.css",
        "site.css",
    ] {
        assert!(out.join(page).is_file(), "missing {page}");
    }
}

#[test]
fn every_local_link_and_image_resolves() {
    let out = build();
    let mut pages = Vec::new();
    html_files(&out, &mut pages);
    let mut broken = Vec::new();
    for page in &pages {
        let html = fs::read_to_string(page).expect("read page");
        for target in attr_values(&html, "href")
            .into_iter()
            .chain(attr_values(&html, "src"))
        {
            if target.is_empty()
                || target.starts_with(['#', '{'])
                || target.contains(':')
                || target.starts_with("//")
            {
                continue;
            }
            let clean = target.split(['#', '?']).next().unwrap_or("");
            let base = if clean.starts_with('/') {
                out.clone()
            } else {
                page.parent().expect("page dir").to_path_buf()
            };
            let path = base.join(clean.trim_start_matches('/'));
            if !(path.is_file() || path.join("index.html").is_file()) {
                broken.push(format!(
                    "{} -> {target}",
                    page.strip_prefix(&out).unwrap_or(page).display()
                ));
            }
        }
    }
    assert!(broken.is_empty(), "broken links:\n{}", broken.join("\n"));
}

#[test]
fn the_home_page_names_what_is_sold_and_what_is_open() {
    let html = fs::read_to_string(build().join("index.html")).expect("home");
    assert!(html.contains("SynthWave"));
    assert!(html.contains("Pixelands"));
    assert!(html.contains("Dodai UI"));
    // Regression: Instruments and watch face development are not shown (not public, not open source).
    assert!(!html.contains("Instruments"));
    assert!(!html.contains("Watch face development"));
}

#[test]
fn the_theme_switch_is_on_every_page() {
    let out = build();
    let mut pages = Vec::new();
    html_files(&out, &mut pages);
    for page in pages
        .iter()
        .filter(|p| !p.ends_with("design-system/showcase/index.html"))
    {
        assert!(
            fs::read_to_string(page)
                .expect("read")
                .contains("data-mode=\"system\""),
            "{}",
            page.display()
        );
    }
}

#[test]
fn copy_dir_keeps_the_tree_and_replaces_files() {
    let a = std::env::temp_dir().join(format!("dodai-copy-a-{}", std::process::id()));
    let b = std::env::temp_dir().join(format!("dodai-copy-b-{}", std::process::id()));
    let _ = fs::remove_dir_all(&a);
    let _ = fs::remove_dir_all(&b);
    fs::create_dir_all(a.join("x/y")).expect("mkdir");
    fs::write(a.join("x/y/f.txt"), "new").expect("write");
    fs::create_dir_all(b.join("x/y")).expect("mkdir");
    fs::write(b.join("x/y/f.txt"), "old").expect("write");
    dodaitech_website::copy_dir(&a, &b).expect("copy");
    assert_eq!(
        fs::read_to_string(b.join("x/y/f.txt")).expect("read"),
        "new"
    );
    assert!(dodaitech_website::copy_dir(&a.join("missing"), &b).is_err());
}

#[test]
fn the_watch_face_page_shows_pixelands_with_its_four_looks() {
    let html = fs::read_to_string(build().join("products/watchfaces/index.html")).expect("page");
    for look in ["Adventure", "Classic", "HD", "Jurassic"] {
        assert!(html.contains(look), "{look}");
    }
    assert!(html.contains("id=\"pixelands\""));
}

#[test]
fn the_watch_face_page_links_the_pixelands_store_listing() {
    let html = fs::read_to_string(build().join("products/watchfaces/index.html")).expect("page");
    assert!(html.contains("https://apps.garmin.com/apps/085ee93f-a356-49d0-96fd-7087eeebdb06"));
}

#[test]
fn the_watch_face_page_links_the_garmin_store_listing() {
    let html = fs::read_to_string(build().join("products/watchfaces/index.html")).expect("page");
    assert!(html.contains("https://apps.garmin.com/apps/bc5757e4-365b-4714-b4a7-b5d720cdc2d6"));
}

#[test]
fn build_site_reports_a_missing_static_directory() {
    let out = std::env::temp_dir().join(format!("dodai-nostatic-{}", std::process::id()));
    assert!(dodaitech_website::build_site(&out.join("missing"), &out).is_err());
}

#[test]
fn every_page_has_a_language_title_and_description() {
    let out = build();
    let mut pages = Vec::new();
    html_files(&out, &mut pages);
    for p in pages.iter().filter(|p| {
        !p.to_string_lossy()
            .replace('\\', "/")
            .contains("design-system/showcase")
    }) {
        let html = fs::read_to_string(p).expect("page");
        for needle in ["<html lang=\"en\"", "<title>", "name=\"description\""] {
            assert!(html.contains(needle), "{} lacks {needle}", p.display());
        }
    }
}

#[test]
fn the_privacy_page_is_generated_in_the_site_look() {
    let html = fs::read_to_string(build().join("privacy/index.html")).expect("privacy");
    assert!(html.contains("<h1>Privacy policy</h1>"));
    for heading in [
        "Summary",
        "Data the watch face reads",
        "Third parties",
        "Children",
        "Changes",
        "Contact",
    ] {
        assert!(html.contains(&format!("<h2>{heading}</h2>")), "{heading}");
    }
    assert!(html.contains("mailto:dodaidev@gmail.com"));
    assert!(html.contains("/site.css") && html.contains("/dodai.css"));
    assert!(html.contains("com.dodai.watchfaces.synthwave"));
}

#[test]
fn the_footer_links_the_privacy_policy_on_every_page() {
    let out = build();
    let mut pages = Vec::new();
    html_files(&out, &mut pages);
    for p in pages.iter().filter(|p| {
        !p.to_string_lossy()
            .replace('\\', "/")
            .contains("design-system/showcase")
    }) {
        let html = fs::read_to_string(p).expect("page");
        assert!(html.contains("href=\"/privacy/\""), "{}", p.display());
    }
}

#[test]
fn the_home_page_offers_the_garmin_store_button() {
    let html = fs::read_to_string(build().join("index.html")).expect("home");
    assert!(html.contains("Get it on Connect IQ"));
    assert!(html.contains("apps.garmin.com/apps/bc5757e4-365b-4714-b4a7-b5d720cdc2d6"));
}

#[test]
fn every_page_has_a_canonical_address_a_social_card_and_a_skip_link() {
    let out = build();
    for dir in dodaitech_website::site::PAGES {
        let file = if dir.is_empty() {
            "index.html".to_string()
        } else {
            format!("{dir}/index.html")
        };
        let html = fs::read_to_string(out.join(&file)).expect("read page");
        let want = if dir.is_empty() {
            "https://dodaitech.dev/".to_string()
        } else {
            format!("https://dodaitech.dev/{dir}/")
        };
        assert!(
            html.contains(&format!("<link rel=\"canonical\" href=\"{want}\">")),
            "{file}: canonical"
        );
        assert!(
            html.contains("og:image\" content=\"https://dodaitech.dev/img/og.png\""),
            "{file}: og:image"
        );
        assert!(html.contains("twitter:card"), "{file}: twitter card");
        assert!(
            html.contains("<a class=\"skip\" href=\"#main\">")
                && html.contains("<main id=\"main\">"),
            "{file}: skip link"
        );
    }
}

#[test]
fn the_sitemap_lists_every_page_and_the_404_page_is_built() {
    let out = build();
    let map = fs::read_to_string(out.join("sitemap.xml")).expect("sitemap");
    for dir in dodaitech_website::site::PAGES {
        let loc = if dir.is_empty() {
            "https://dodaitech.dev/".to_string()
        } else {
            format!("https://dodaitech.dev/{dir}/")
        };
        assert!(
            map.contains(&format!("<loc>{loc}</loc>")),
            "sitemap misses {loc}"
        );
    }
    let nf = fs::read_to_string(out.join("404.html")).expect("404 page");
    assert!(nf.contains("Page not found") && !nf.contains("rel=\"canonical\""));
    assert!(out.join("img/og.png").is_file() && out.join("_headers").is_file());
}

#[test]
fn pictures_below_the_fold_load_lazily() {
    let out = build();
    let html = fs::read_to_string(out.join("index.html")).expect("home");
    assert!(html.contains("<img loading=\"lazy\" decoding=\"async\" "));
    assert!(html.matches("<img ").count() > html.matches("<img loading=").count());
}
