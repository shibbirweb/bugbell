use app::actions::quote_sentry_data::{clean_line, data_block, shorten_data_blocks, without_query_strings};

#[test]
fn query_strings_and_sign_ins_are_cut_and_other_text_stays() {
    for (text, expected) in [
        ("GET /orders?id=5 failed", "GET /orders failed"),
        ("GET /orders?id=5", "GET /orders"),
        ("https://a.example/x?q#frag", "https://a.example/x"),
        ("https://a.example/#access_token=abc", "https://a.example/"),
        ("fetch('/a?x=1','/b?y=2')", "fetch('/a','/b')"),
        ("index.php?id=4&x=1,2;3", "index.php"),
        ("https://ada:secret@a.example/x", "https://a.example/x"),
        ("mysql://root:secret@db/shop", "mysql://db/shop"),
        ("Is it there? Yes, ada@example.com", "Is it there? Yes, ada@example.com"),
        ("Orders#show for issue #12", "Orders#show for issue #12"),
        ("order?.total is undefined", "order?.total is undefined"),
        ("WHERE id = ? AND a=?", "WHERE id = ? AND a=?"),
    ] {
        assert_eq!(without_query_strings(text), expected);
    }
}

#[test]
fn a_line_is_one_line_without_hidden_characters() {
    assert_eq!(clean_line("a\r\nb\tc\u{0}d\u{200b}e  ", 100), "a  b    c de");
    assert_eq!(clean_line("ééééé", 3), "ééé...");
}

#[test]
fn the_longest_block_is_shortened_first_and_the_rest_stays() {
    let lines = |count: usize| -> Vec<String> { (1..=count).map(|number| format!("line {number}")).collect() };
    let long_block = data_block("stack trace", &lines(300));
    let short_block = data_block("tags", &lines(3));
    let prompt = format!("Before\n{long_block}\n{short_block}\n> my own quote\nTask: fix it");

    let shortened = shorten_data_blocks(&prompt, 1_000);

    assert!(shortened.chars().count() <= 1_000);
    assert!(shortened.chars().count() > 900);
    assert!(shortened.contains("\n> (shortened to fit the Claude Desktop link)\n[End of Sentry data: stack trace]\n"));
    assert!(shortened.contains(&short_block));
    assert!(shortened.ends_with("\n> my own quote\nTask: fix it"));
    assert_eq!(shorten_data_blocks(&prompt, 10_000), prompt);

    let as_short_as_it_gets = shorten_data_blocks(&prompt, 10);
    assert!(as_short_as_it_gets.contains("> line 1\n"));
    assert!(as_short_as_it_gets.ends_with("Task: fix it"));
}
