#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Inspect,
    Prepare,
    FormatP1,
    WriteP2,
    WriteMbr,
    Done,
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub stage: Stage,
    pub percent: u8,
}

pub trait ProgressSink {
    fn on_progress(&mut self, progress: Progress);
}

impl ProgressSink for () {
    fn on_progress(&mut self, _progress: Progress) {}
}

impl<F: FnMut(Progress)> ProgressSink for F {
    fn on_progress(&mut self, progress: Progress) {
        self(progress);
    }
}

pub fn report(sink: &mut dyn ProgressSink, stage: Stage, percent: u8) {
    sink.on_progress(Progress { stage, percent });
}
