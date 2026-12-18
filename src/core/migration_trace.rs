//! Native-only diagnostic wrapper. No extra command, no synthetic receipt.
use super::{ActorId, CommandSink, Tick};
use std::fmt::{Arguments, Debug};

pub(crate) fn enabled(tick: Tick) -> bool {
    if std::env::var("SKYLYN_M02_TRACE").ok().as_deref() != Some("1") {
        return false;
    }
    let bound = |key: &str, default: Tick| {
        std::env::var(key).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
    };
    tick >= bound("SKYLYN_M02_FROM", 0) && tick <= bound("SKYLYN_M02_TO", Tick::MAX)
}

pub(crate) fn emit(stream: u64, tick: Tick, stage: &str, payload: Arguments<'_>) {
    // Debug-escape the payload so each record occupies one physical line.
    eprintln!("SKYLYN_M02\t1\tskylyn\t{stream}\t{tick}\t{stage}\t{:?}", payload.to_string());
}

pub(crate) struct TraceSink<'a, S> {
    pub inner: &'a mut S,
    pub stream: u64,
    pub tick: Tick,
}

impl<A: Debug, S: CommandSink<A>> CommandSink<A> for TraceSink<'_, S> {
    fn submit(&mut self, actor: ActorId, action: &A) -> bool {
        let accepted = self.inner.submit(actor, action);
        emit(self.stream, self.tick, "sink", format_args!(
            "actor={actor:?} action={action:?} immediate_accept={accepted}"
        ));
        accepted
    }
}
