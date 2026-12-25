//! The values of placeholders as one board keeps them: each is read again only when it is older
//! than the `render-every` of the text that asks, whichever frame or score that is.

use std::collections::HashMap;

use super::template::Source;

#[derive(Debug, Default)]
pub struct Kept(HashMap<String, (Option<String>, u64)>);

/// A source that answers from the kept values while they are young enough.
pub struct Reading<'a> {
    kept: &'a mut Kept,
    source: &'a mut dyn Source,
    tick: u64,
    max_age: u64,
    /// When the oldest value given out was read.
    oldest: u64,
    /// Some value asked for was still on its way.
    pending: bool,
}

impl Reading<'_> {
    /// A text filled here is as old as its oldest value.
    pub fn oldest(&self) -> u64 {
        self.oldest
    }

    pub fn pending_seen(&self) -> bool {
        self.pending
    }
}

impl Kept {
    pub fn reading<'a>(
        &'a mut self,
        source: &'a mut dyn Source,
        tick: u64,
        max_age: u64,
    ) -> Reading<'a> {
        Reading {
            kept: self,
            source,
            tick,
            max_age,
            oldest: tick,
            pending: false,
        }
    }
}

impl Source for Reading<'_> {
    fn value(&mut self, name: &str) -> Option<String> {
        if let Some((value, at)) = self.kept.0.get(name)
            && self.tick - at < self.max_age
        {
            self.oldest = self.oldest.min(*at);
            return value.clone();
        }
        let value = self.source.value(name);
        if value.is_some() || !self.source.pending(name) {
            let entry = (value.clone(), self.tick);
            self.kept.0.insert(name.to_owned(), entry);
        } else {
            self.pending = true;
        }
        value
    }

    fn permitted(&mut self, node: &str) -> bool {
        self.source.permitted(node)
    }

    fn pending(&self, name: &str) -> bool {
        self.source.pending(name)
    }
}
