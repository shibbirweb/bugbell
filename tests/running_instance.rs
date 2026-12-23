use app::services::running_instance::RunningInstance;
use app::testing::TempDir;

#[test]
fn a_second_start_asks_the_first_one_to_show_itself_once() {
    let temp = TempDir::new("running-instance");
    let data_dir = temp.path().join("data");
    let first = RunningInstance::claim(&data_dir).unwrap().expect("nothing runs yet");
    assert!(!first.take_show_request());

    assert!(RunningInstance::claim(&data_dir).unwrap().is_none());

    assert!(first.take_show_request());
    assert!(!first.take_show_request());
}

#[test]
fn bugbell_starts_again_after_the_first_one_ended() {
    let temp = TempDir::new("running-instance-ended");
    let first = RunningInstance::claim(temp.path()).unwrap().expect("nothing runs yet");
    assert!(RunningInstance::claim(temp.path()).unwrap().is_none());
    drop(first);

    let next = RunningInstance::claim(temp.path())
        .unwrap()
        .expect("the first one ended");

    assert!(!next.take_show_request(), "a request for the first one is not kept");
}
