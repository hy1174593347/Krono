// krono_desktop 的 sync__tmdb 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/tmdb.rs (mod tests)

use super::*;

#[test]
fn builds_w342_poster_urls() {
    assert_eq!(
        poster_w342_url("/abc.jpg"),
        "https://image.tmdb.org/t/p/w342/abc.jpg"
    );
    assert_eq!(
        poster_w342_url("abc.jpg"),
        "https://image.tmdb.org/t/p/w342/abc.jpg"
    );
}

#[test]
fn detects_v4_bearer_vs_v3_key() {
    assert!(!is_v4_bearer_token("a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6"));
    let jwt = format!("{}.{}.{}", "a".repeat(30), "b".repeat(30), "c".repeat(20));
    assert!(is_v4_bearer_token(&jwt));
}

#[test]
fn encodes_query_utf8() {
    assert_eq!(
        encode_query_component("Дюна 2"),
        "%D0%94%D1%8E%D0%BD%D0%B0%202"
    );
}

#[test]
fn deduplicates_recommendations_excluding_existing() {
    let mk = |id: &str, vote: f64| TmdbSearchItem {
        tmdb_id: id.into(),
        kind: TmdbMediaKind::Movie,
        title: format!("Movie {id}"),
        year: Some(2020),
        vote_average: Some(vote),
        poster_path: None,
        overview: String::new(),
    };
    let existing: HashSet<String> = ["10".to_string()].into_iter().collect();
    let res = deduplicate_recommendations(
        vec![mk("10", 9.0), mk("20", 7.5), mk("30", 8.0), mk("20", 7.5)],
        &existing,
    );
    assert_eq!(
        res.iter().map(|i| i.tmdb_id.as_str()).collect::<Vec<_>>(),
        vec!["20", "30"]
    );
}

#[test]
fn builds_discover_path_with_mapped_genre_ids() {
    let movie_ids = resolve_tmdb_genre_ids(TmdbMediaKind::Movie, &[1, 3]);
    assert_eq!(movie_ids, vec![878, 18]);
    let tv_ids = resolve_tmdb_genre_ids(TmdbMediaKind::Tv, &[1, 5]);
    assert_eq!(tv_ids, vec![10765, 10759]);

    let p = build_discover_path(TmdbMediaKind::Movie, &movie_ids, "ru-RU");
    assert!(p.starts_with("/discover/movie?with_genres=878,18"));
    assert!(p.contains("language=ru-RU"));
}

#[test]
fn parses_openlibrary_json_with_covers_and_fallbacks() {
    let raw = r#"{
            "docs": [
                {
                    "key": "/works/OL123W",
                    "title": "Dune",
                    "author_name": ["Frank Herbert"],
                    "first_publish_year": 1965,
                    "cover_i": 823456,
                    "subject": ["Science fiction", "Desert"]
                },
                {
                    "key": "/works/OL999W",
                    "title": "No Cover Book"
                }
            ]
        }"#;
    let items = parse_openlibrary_json(raw).expect("valid json");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].external_id, "ol:/works/OL123W");
    assert_eq!(items[0].author, "Frank Herbert");
    assert_eq!(items[0].year, Some(1965));
    assert_eq!(
        items[0].cover_url.as_deref(),
        Some("https://covers.openlibrary.org/b/id/823456-M.jpg")
    );
    assert_eq!(items[0].summary, "Science fiction, Desert");
    assert_eq!(items[1].cover_url, None);
    assert_eq!(items[1].author, "");
}

#[test]
fn openlibrary_transport_error_omits_query_secrets_and_error_chain() {
    for (lang, expected) in [
        (Lang::En, "OpenLibrary — Connection error"),
        (Lang::Ru, "OpenLibrary — Ошибка подключения"),
    ] {
        let err = ureq::get("unsupported://openlibrary.org/?q=private-search&api_key=secret")
            .call()
            .unwrap_err();
        assert!(matches!(err, ureq::Error::Transport(_)));
        assert_eq!(format_openlibrary_error(err, lang), expected);
    }
}

#[test]
fn sanitize_url_secrets_redacts_api_key_and_bearer() {
    let msg =
        "https://api.themoviedb.org/3/search/multi?query=dune&api_key=SECRET_KEY_123&language=ru";
    let clean = sanitize_url_secrets(msg);
    assert!(!clean.contains("SECRET_KEY_123"), "{clean}");
    assert!(clean.contains("api_key=***&language=ru"), "{clean}");

    let auth = "header Authorization: Bearer tok_super_secret failed";
    let clean_auth = sanitize_url_secrets(auth);
    assert!(!clean_auth.contains("tok_super_secret"), "{clean_auth}");
    assert!(clean_auth.contains("Bearer ***"), "{clean_auth}");
}
