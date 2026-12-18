use app::actions::page_issue_list::{IssuePage, issue_page, next_shown_limit, show_more_text};

#[test]
fn the_first_page_lists_one_load_and_counts_the_rest() {
    let page = issue_page(25, 10);

    assert_eq!(
        page,
        IssuePage {
            shown_count: 10,
            left_count: 15,
        }
    );
    assert_eq!(show_more_text(page), "Show more (15 left)");
}

#[test]
fn show_more_adds_the_next_load() {
    let first_page = issue_page(25, 10);

    let second_page = issue_page(25, next_shown_limit(first_page.shown_count, 10));

    assert_eq!(
        second_page,
        IssuePage {
            shown_count: 20,
            left_count: 5,
        }
    );
    assert_eq!(show_more_text(second_page), "Show more (5 left)");
}

#[test]
fn the_last_page_is_shorter_and_hides_show_more() {
    let second_page = issue_page(25, 20);

    let last_page = issue_page(25, next_shown_limit(second_page.shown_count, 10));

    assert_eq!(
        last_page,
        IssuePage {
            shown_count: 25,
            left_count: 0,
        }
    );
    assert_eq!(show_more_text(last_page), "");
}

#[test]
fn an_empty_list_shows_nothing_and_no_button() {
    let page = issue_page(0, 10);

    assert_eq!(
        page,
        IssuePage {
            shown_count: 0,
            left_count: 0,
        }
    );
    assert_eq!(show_more_text(page), "");
}

#[test]
fn a_list_that_fits_one_load_has_no_button() {
    let page = issue_page(10, 10);

    assert_eq!(page.shown_count, 10);
    assert_eq!(show_more_text(page), "");
}

#[test]
fn a_shrunken_list_after_an_action_keeps_the_limit() {
    let page = issue_page(14, 20);

    assert_eq!(
        page,
        IssuePage {
            shown_count: 14,
            left_count: 0,
        }
    );
}
