use super::*;

fn config() -> Config {
    Config {
        provider: "simulated".into(),
        language: "bg-BG".into(),
        format: AudioFormat::F32Mono16Khz,
        capabilities: Capabilities {
            interim_results: true,
        },
        limits: Limits::default(),
    }
}

fn session() -> Session {
    Session::new(config()).ok().unwrap()
}

fn segment(id: u32, revision: u32, text: &str, finalized: bool) -> Event {
    Event::Segment {
        id,
        revision,
        text: text.into(),
        finalized,
    }
}

fn feed(session: &mut Session, event: Event, now: Instant) -> Update {
    let session_id = session.id();
    session.apply(ProviderEvent { session_id, event }, now)
}

fn complete(session: &mut Session, count: u32, now: Instant) {
    session.request_finish(now);
    feed(
        session,
        Event::Complete {
            segment_count: count,
        },
        now,
    );
}

#[test]
fn revised_partials_are_display_only_and_final_text_is_handed_off_once() {
    let now = Instant::now();
    let mut session = session();
    feed(&mut session, segment(0, 0, "Проб", false), now);
    assert_eq!(session.preview(), "Проб");
    assert_eq!(session.take_outcome(), None);
    feed(&mut session, segment(0, 1, "Проба", false), now);
    assert_eq!(session.preview(), "Проба");
    feed(&mut session, segment(0, 1, "Проба", true), now);
    assert_eq!(session.take_outcome(), None);
    complete(&mut session, 1, now);
    assert_eq!(session.status(), Status::Complete);
    assert_eq!(session.take_outcome(), Some(Ok("Проба".into())));
    assert_eq!(session.take_outcome(), None);
    assert_eq!(session.preview(), "");
}

#[test]
fn out_of_order_finals_keep_intentional_repeated_words() {
    let now = Instant::now();
    let mut session = session();
    for event in [
        segment(2, 0, "работи", true),
        segment(0, 0, "да", true),
        segment(1, 0, "да", true),
        segment(1, 0, "да", true),
    ] {
        feed(&mut session, event, now);
    }
    complete(&mut session, 3, now);
    assert_eq!(session.take_outcome(), Some(Ok("да да работи".into())));
}

#[test]
fn stale_revisions_and_late_partials_do_not_replace_final_text() {
    let now = Instant::now();
    let mut session = session();
    feed(&mut session, segment(0, 3, "final", true), now);
    for event in [
        segment(0, 2, "old", true),
        segment(0, 4, "late partial", false),
        segment(0, 3, "final", true),
    ] {
        assert_eq!(feed(&mut session, event, now), Update::Ignored);
    }
    assert_eq!(session.preview(), "final");
    complete(&mut session, 1, now);
    assert_eq!(session.take_outcome(), Some(Ok("final".into())));
}

#[test]
fn conflicting_final_or_equal_revision_fails_without_delivering_text() {
    let now = Instant::now();
    for finalized in [false, true] {
        let mut session = session();
        feed(&mut session, segment(0, 1, "first", finalized), now);
        feed(&mut session, segment(0, 1, "conflict", true), now);
        assert_eq!(session.preview(), "");
        assert_eq!(
            session.take_outcome(),
            Some(Err(Failure::ConflictingSegment))
        );
    }
}

#[test]
fn audio_queue_drains_in_order_and_overflow_fails_closed() {
    let mut settings = config();
    settings.limits.audio_samples = 3;
    let mut session = Session::new(settings).ok().unwrap();
    session.push_audio(&[0.1, 0.2, 0.3]).unwrap();
    assert_eq!(session.take_audio(2), [0.1, 0.2]);
    session.push_audio(&[0.4, 0.5]).unwrap();
    assert_eq!(session.queued_audio_samples(), 3);
    assert_eq!(session.push_audio(&[0.6]), Err(Failure::AudioBacklogFull));
    assert_eq!(session.queued_audio_samples(), 0);
    assert!(session.take_audio(100).is_empty());
    assert_eq!(session.take_outcome(), Some(Err(Failure::AudioBacklogFull)));
    assert_eq!(session.push_audio(&[0.1]), Err(Failure::Closed));
    assert_eq!(session.take_outcome(), None);
}

#[test]
fn non_finite_and_out_of_range_audio_never_reaches_a_provider() {
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.1, -1.1] {
        let mut session = session();
        session.push_audio(&[-1.0, 0.0, 1.0]).unwrap();
        assert_eq!(
            session.push_audio(&[0.2, invalid]),
            Err(Failure::InvalidAudio)
        );
        assert!(session.take_audio(10).is_empty());
        assert_eq!(session.take_outcome(), Some(Err(Failure::InvalidAudio)));
    }
}

#[test]
fn finish_drains_accepted_audio_and_refuses_new_audio() {
    let now = Instant::now();
    let mut session = session();
    session.push_audio(&[0.1, 0.2]).unwrap();
    assert!(session.request_finish(now));
    assert_eq!(session.push_audio(&[0.3]), Err(Failure::Closed));
    assert_eq!(session.take_audio(10), [0.1, 0.2]);
    feed(&mut session, segment(0, 0, "done", true), now);
    complete(&mut session, 1, now);
    assert_eq!(session.take_outcome(), Some(Ok("done".into())));
}

#[test]
fn completion_cannot_skip_queued_audio_or_an_explicit_stop() {
    let now = Instant::now();
    let mut recording = session();
    feed(&mut recording, Event::Complete { segment_count: 0 }, now);
    assert_eq!(
        recording.take_outcome(),
        Some(Err(Failure::UnexpectedCompletion))
    );
    let mut queued = session();
    queued.push_audio(&[0.1]).unwrap();
    complete(&mut queued, 0, now);
    assert_eq!(
        queued.take_outcome(),
        Some(Err(Failure::UnexpectedCompletion))
    );
}

#[test]
fn missing_segments_and_unfinalized_hypotheses_refuse_delivery() {
    let now = Instant::now();
    for (event, count) in [
        (segment(1, 0, "gap", true), 1),
        (segment(0, 0, "partial", false), 1),
        (segment(0, 0, "missing next", true), 2),
    ] {
        let mut session = session();
        feed(&mut session, event, now);
        complete(&mut session, count, now);
        assert_eq!(
            session.take_outcome(),
            Some(Err(Failure::MissingFinalSegment))
        );
        assert_eq!(session.preview(), "");
    }
}

#[test]
fn cancelling_during_finish_ignores_all_late_provider_events() {
    let now = Instant::now();
    let mut session = session();
    feed(&mut session, segment(0, 0, "visible", false), now);
    session.push_audio(&[0.1]).unwrap();
    session.request_finish(now);
    session.cancel();
    for event in [
        segment(0, 1, "late final", true),
        Event::Complete { segment_count: 1 },
        Event::Failed(Failure::Transport),
    ] {
        assert_eq!(feed(&mut session, event, now), Update::Ignored);
    }
    assert_eq!(session.preview(), "");
    assert_eq!(session.queued_audio_samples(), 0);
    assert_eq!(session.take_outcome(), Some(Err(Failure::Cancelled)));
    session.shutdown();
    assert_eq!(session.take_outcome(), None);
}

#[test]
fn repeated_stop_does_not_extend_the_finish_deadline() {
    let now = Instant::now();
    let mut settings = config();
    settings.limits.finish_timeout = Duration::from_secs(2);
    let mut session = Session::new(settings).ok().unwrap();
    session.request_finish(now);
    assert!(!session.request_finish(now + Duration::from_secs(1)));
    session.tick(now + Duration::from_secs(1));
    assert_eq!(session.status(), Status::Finishing);
    feed(
        &mut session,
        Event::Complete { segment_count: 0 },
        now + Duration::from_secs(2),
    );
    assert_eq!(session.take_outcome(), Some(Err(Failure::FinishTimeout)));
    assert_eq!(session.preview(), "");
}

#[test]
fn completed_outcome_cannot_be_overwritten_or_delivered_again() {
    let now = Instant::now();
    let mut session = session();
    feed(&mut session, segment(0, 0, "saved", true), now);
    complete(&mut session, 1, now);
    session.cancel();
    session.shutdown();
    assert_eq!(
        feed(&mut session, Event::Failed(Failure::Transport), now),
        Update::Ignored
    );
    assert_eq!(session.take_outcome(), Some(Ok("saved".into())));
    complete(&mut session, 1, now);
    assert_eq!(session.take_outcome(), None);
}

#[test]
fn failure_and_shutdown_clear_audio_and_preview_without_implicit_fallback() {
    let now = Instant::now();
    for failure in [Failure::Transport, Failure::Shutdown] {
        let mut session = session();
        session.push_audio(&[0.1]).unwrap();
        feed(&mut session, segment(0, 0, "provisional", false), now);
        if failure == Failure::Shutdown {
            session.shutdown();
        } else {
            feed(&mut session, Event::Failed(failure), now);
        }
        assert_eq!(session.config().provider, "simulated");
        assert_eq!(session.config().language, "bg-BG");
        assert_eq!(session.queued_audio_samples(), 0);
        assert_eq!(session.preview(), "");
        assert_eq!(session.take_outcome(), Some(Err(failure)));
        assert_eq!(session.take_outcome(), None);
    }
}

#[test]
fn transcript_bounds_count_utf8_bytes_and_inserted_separators() {
    let now = Instant::now();
    let mut settings = config();
    settings.limits.transcript_bytes = 5;
    let mut session = Session::new(settings).ok().unwrap();
    feed(&mut session, segment(0, 0, "да", true), now);
    assert_eq!(session.preview(), "да");
    feed(&mut session, segment(1, 0, "a", true), now);
    assert_eq!(session.take_outcome(), Some(Err(Failure::TranscriptLimit)));
}

#[test]
fn replacing_a_partial_releases_its_previous_byte_budget() {
    let now = Instant::now();
    let mut settings = config();
    settings.limits.transcript_bytes = 5;
    let mut session = Session::new(settings).ok().unwrap();
    feed(&mut session, segment(0, 0, "abcde", false), now);
    feed(&mut session, segment(0, 1, "a", true), now);
    feed(&mut session, segment(1, 0, "bcd", true), now);
    complete(&mut session, 2, now);
    assert_eq!(session.take_outcome(), Some(Ok("a bcd".into())));
}

#[test]
fn segment_ids_and_capabilities_are_enforced_before_accepting_text() {
    let now = Instant::now();
    let mut settings = config();
    settings.limits.segments = 1;
    let mut bounded = Session::new(settings).ok().unwrap();
    feed(&mut bounded, segment(1, 0, "outside", true), now);
    assert_eq!(bounded.take_outcome(), Some(Err(Failure::SegmentLimit)));
    let mut settings = config();
    settings.capabilities.interim_results = false;
    let mut final_only = Session::new(settings).ok().unwrap();
    feed(&mut final_only, segment(0, 0, "interim", false), now);
    assert_eq!(
        final_only.take_outcome(),
        Some(Err(Failure::UnsupportedInterim))
    );
}

#[test]
fn silent_finish_is_empty_and_new_sessions_do_not_inherit_ids_or_text() {
    let now = Instant::now();
    let mut silent = session();
    complete(&mut silent, 0, now);
    assert_eq!(silent.take_outcome(), Some(Ok(String::new())));
    for text in ["first", "second"] {
        let mut next = session();
        feed(&mut next, segment(0, 0, text, true), now);
        complete(&mut next, 1, now);
        assert_eq!(next.take_outcome(), Some(Ok(text.into())));
    }
}

#[test]
fn events_from_a_previous_recording_cannot_change_a_new_session() {
    let now = Instant::now();
    let mut previous = session();
    let old_id = previous.id();
    previous.cancel();
    let mut next = session();
    assert_ne!(old_id, next.id());
    for event in [
        segment(0, 0, "old recording", true),
        Event::Complete { segment_count: 1 },
        Event::Failed(Failure::Transport),
    ] {
        let update = next.apply(
            ProviderEvent {
                session_id: old_id,
                event,
            },
            now,
        );
        assert_eq!(update, Update::Ignored);
    }
    assert_eq!(next.status(), Status::Recording);
    assert_eq!(next.preview(), "");
    assert_eq!(next.take_outcome(), None);
    feed(&mut next, segment(0, 0, "new recording", true), now);
    complete(&mut next, 1, now);
    assert_eq!(next.take_outcome(), Some(Ok("new recording".into())));
}

#[test]
fn invalid_configuration_is_rejected_without_starting_a_session() {
    let mut settings = config();
    settings.provider.clear();
    assert_eq!(Session::new(settings).err(), Some(Failure::InvalidConfig));
    let mut settings = config();
    settings.language.clear();
    assert_eq!(Session::new(settings).err(), Some(Failure::InvalidConfig));
    for limits in [
        Limits {
            audio_samples: 0,
            ..Limits::default()
        },
        Limits {
            segments: 0,
            ..Limits::default()
        },
        Limits {
            transcript_bytes: 0,
            ..Limits::default()
        },
        Limits {
            finish_timeout: Duration::ZERO,
            ..Limits::default()
        },
    ] {
        let mut settings = config();
        settings.limits = limits;
        assert_eq!(Session::new(settings).err(), Some(Failure::InvalidConfig));
    }
}
