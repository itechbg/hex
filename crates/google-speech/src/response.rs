use google_cloud_speech_v2::model::StreamingRecognizeResponse;
use itech_speech::Event;

use crate::Error;

#[derive(Default)]
pub(crate) struct Mapper {
    next_final: u32,
    revision: u32,
    last_final: Option<((i64, i32), String)>,
}

impl Mapper {
    pub(crate) fn count(&self) -> u32 {
        self.next_final
    }

    pub(crate) fn events(
        &mut self,
        response: StreamingRecognizeResponse,
    ) -> Result<Vec<Event>, Error> {
        if response.results.len() > 64 {
            return Err(Error::Protocol);
        }
        self.revision = self.revision.checked_add(1).ok_or(Error::Protocol)?;
        let mut events = Vec::new();
        let mut interim = Vec::new();
        let mut bytes = 0usize;
        for result in response.results {
            let Some(alternative) = result.alternatives.into_iter().next() else {
                return Err(Error::Protocol);
            };
            let text = alternative.transcript;
            bytes = bytes.checked_add(text.len()).ok_or(Error::Protocol)?;
            if bytes > 1024 * 1024 {
                return Err(Error::Protocol);
            }
            if result.is_final {
                let offset = result
                    .result_end_offset
                    .map(|end| (end.seconds(), end.nanos()));
                if let (Some(offset), Some((previous, previous_text))) = (offset, &self.last_final)
                {
                    if offset < *previous || (offset == *previous && text == *previous_text) {
                        continue;
                    }
                    if offset == *previous {
                        return Err(Error::Protocol);
                    }
                }
                if let Some(offset) = offset {
                    self.last_final = Some((offset, text.clone()));
                }
                events.push(Event::Segment {
                    id: self.next_final,
                    revision: self.revision,
                    text,
                    finalized: true,
                });
                self.next_final = self.next_final.checked_add(1).ok_or(Error::Protocol)?;
            } else {
                interim.push(text);
            }
        }
        if !interim.is_empty() {
            events.push(Event::Segment {
                id: self.next_final,
                revision: self.revision,
                text: interim.join(" "),
                finalized: false,
            });
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(text: &str, final_result: bool, offset: &str) -> StreamingRecognizeResponse {
        serde_json::from_value(serde_json::json!({
            "results": [{
                "alternatives": [{"transcript": text}],
                "isFinal": final_result,
                "resultEndOffset": offset
            }]
        }))
        .unwrap()
    }

    #[test]
    fn final_ids_follow_boundaries_not_matching_words() {
        let mut mapper = Mapper::default();
        for (offset, id) in [("1s", 0), ("2s", 1)] {
            let events = mapper.events(response("да", true, offset)).unwrap();
            assert!(
                matches!(&events[0], Event::Segment { id: actual, finalized: true, .. } if *actual == id)
            );
        }
        assert!(
            mapper
                .events(response("да", true, "2s"))
                .unwrap()
                .is_empty()
        );
        assert_eq!(mapper.count(), 2);
    }

    #[test]
    fn revised_interim_results_reuse_one_segment_id() {
        let mut mapper = Mapper::default();
        for text in ["те", "тест"] {
            let events = mapper.events(response(text, false, "1s")).unwrap();
            assert!(matches!(
                &events[0],
                Event::Segment {
                    id: 0,
                    finalized: false,
                    ..
                }
            ));
        }
        assert_eq!(mapper.count(), 0);
    }
}
