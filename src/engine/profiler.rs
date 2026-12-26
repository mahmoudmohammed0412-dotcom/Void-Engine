//! Measures what takes time in each frame. The Profiler panel of the editor shows it.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

/// How many frames the Profiler remembers.
pub const HISTORY: usize = 240;

/// A part of the engine that is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Scripts,
    Physics,
    Particles,
    Transforms,
    Drawing,
    /// Until the screen or the graphics card is ready for the next picture.
    Waiting,
}

impl Section {
    pub const ALL: [Self; 6] = [
        Self::Scripts,
        Self::Physics,
        Self::Particles,
        Self::Transforms,
        Self::Drawing,
        Self::Waiting,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawCounts {
    pub objects: usize,
    /// The camera can not see them, so they were skipped.
    pub hidden: usize,
    /// Far away, so they were drawn with a simpler model.
    pub simpler: usize,
    pub draw_calls: usize,
    pub triangles: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub total: Duration,
    /// The time of the graphics card, from a few frames before.
    pub gpu: Duration,
    pub counts: DrawCounts,
    sections: [Duration; Section::ALL.len()],
    /// The scripts of all objects together, by the name of the script.
    pub scripts: BTreeMap<String, Duration>,
}

impl Frame {
    pub fn section(&self, section: Section) -> Duration {
        self.sections[section as usize]
    }

    /// What the processor did, without the waiting.
    pub fn work(&self) -> Duration {
        self.total.saturating_sub(self.section(Section::Waiting))
    }

    /// The work that belongs to no section, such as the panels of the editor.
    pub fn other(&self) -> Duration {
        self.total.saturating_sub(self.sections.iter().sum())
    }
}

/// `ctx.profiler`, filled by the engine in each frame.
pub struct Profiler {
    current: Frame,
    frames: VecDeque<Frame>,
    started: Instant,
}

impl Default for Profiler {
    fn default() -> Self {
        Self { current: Frame::default(), frames: VecDeque::new(), started: Instant::now() }
    }
}

impl Profiler {
    /// Adds the time since `started`.
    pub fn add(&mut self, section: Section, started: Instant) {
        self.current.sections[section as usize] += started.elapsed();
    }

    pub(crate) fn add_script(&mut self, name: String, started: Instant) {
        *self.current.scripts.entry(name).or_default() += started.elapsed();
    }

    pub(crate) fn add_counts(&mut self, counts: DrawCounts) {
        let sum = &mut self.current.counts;
        sum.objects += counts.objects;
        sum.hidden += counts.hidden;
        sum.simpler += counts.simpler;
        sum.draw_calls += counts.draw_calls;
        sum.triangles += counts.triangles;
    }

    pub(crate) fn end_frame(&mut self, gpu: Duration) {
        let now = Instant::now();
        let mut frame = std::mem::take(&mut self.current);
        frame.total = now - self.started;
        frame.gpu = gpu;
        self.started = now;
        if self.frames.len() == HISTORY {
            self.frames.pop_front();
        }
        self.frames.push_back(frame);
    }

    /// The last frames, the newest at the end.
    pub fn frames(&self) -> &VecDeque<Frame> {
        &self.frames
    }

    /// The middle of the last `count` frames, so the numbers can be read.
    pub fn average(&self, count: usize) -> Frame {
        let skipped = self.frames.len().saturating_sub(count);
        let frames = self.frames.len() - skipped;
        let mut sum = Frame::default();
        if frames == 0 {
            return sum;
        }
        for frame in self.frames.iter().skip(skipped) {
            sum.total += frame.total;
            sum.gpu += frame.gpu;
            for (sum, time) in sum.sections.iter_mut().zip(&frame.sections) {
                *sum += *time;
            }
            for (name, time) in &frame.scripts {
                *sum.scripts.entry(name.clone()).or_default() += *time;
            }
        }
        let divide = |time: &mut Duration| *time /= frames as u32;
        divide(&mut sum.total);
        divide(&mut sum.gpu);
        sum.sections.iter_mut().for_each(divide);
        sum.scripts.values_mut().for_each(divide);
        // half an object says nothing
        sum.counts = self.frames.back().map(|frame| frame.counts).unwrap_or_default();
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_only_the_last_frames() {
        let mut profiler = Profiler::default();
        assert_eq!(profiler.average(10).total, Duration::ZERO);
        for _ in 0..HISTORY + 5 {
            profiler.end_frame(Duration::from_millis(2));
        }
        assert_eq!(profiler.frames().len(), HISTORY);
        assert_eq!(profiler.average(10).gpu, Duration::from_millis(2));
    }

    #[test]
    fn the_rest_of_a_frame_is_other_work() {
        let ms = Duration::from_millis;
        let mut frame = Frame { total: ms(16), ..Default::default() };
        frame.sections[Section::Drawing as usize] = ms(3);
        frame.sections[Section::Waiting as usize] = ms(9);
        assert_eq!((frame.work(), frame.other()), (ms(7), ms(4)));
    }
}
