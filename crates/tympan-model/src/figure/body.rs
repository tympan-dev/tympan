//! What a figure draws besides its boxes and edges: charts, a sequence or a timeline.

use crate::chart::Chart;
use crate::id::Name;
use crate::sequence::Sequence;
use crate::timeline::Timeline;

/// The charts of a figure: those embedded in a diagram's `areas`, or the one a figure is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Charts {
    /// Every `[chart.<id>]` arranged in the diagram's `areas`, in source order; often none.
    Embedded(Vec<Chart>),
    /// The figure is one standalone chart, without `areas` and without boxes.
    Standalone(Box<Chart>),
}

impl Default for Charts {
    fn default() -> Charts {
        Charts::Embedded(Vec::new())
    }
}

impl Charts {
    /// Every chart of the figure, whether standalone or embedded in a diagram.
    #[must_use]
    pub fn all(&self) -> &[Chart] {
        match self {
            Charts::Embedded(charts) => charts,
            Charts::Standalone(chart) => std::slice::from_ref(&**chart),
        }
    }

    /// The chart, when the figure is one standalone chart.
    #[must_use]
    pub fn standalone(&self) -> Option<&Chart> {
        match self {
            Charts::Embedded(_) => None,
            Charts::Standalone(chart) => Some(chart),
        }
    }

    /// The charts embedded inside a diagram's `areas` (empty for a standalone chart figure).
    #[must_use]
    pub fn embedded(&self) -> &[Chart] {
        match self {
            Charts::Embedded(charts) => charts,
            Charts::Standalone(_) => &[],
        }
    }

    /// The chart with id `name`, if this figure has one.
    #[must_use]
    pub fn named(&self, name: &Name) -> Option<&Chart> {
        self.all().iter().find(|c| c.name.value == *name)
    }

    /// First kernel stroke group index assigned to the chart `name`.
    #[must_use]
    pub fn group_base(&self, name: &Name) -> Option<usize> {
        let mut base = 0_usize;
        for chart in self.all() {
            if chart.name.value == *name {
                return Some(base);
            }
            base = base.saturating_add(chart.stroke_groups());
        }
        None
    }

    /// Resolves a kernel stroke group index to its owning chart and local group index.
    #[must_use]
    pub fn for_group(&self, group: usize) -> Option<(&Chart, usize)> {
        let mut base = 0_usize;
        for chart in self.all() {
            let count = chart.stroke_groups();
            let end = base.saturating_add(count);
            if group >= base && group < end {
                return Some((chart, group.saturating_sub(base)));
            }
            base = end;
        }
        None
    }
}

/// What a figure draws besides the boxes and edges of its parts. A figure has one of these.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Body {
    /// A diagram with its embedded charts, or a figure that is one chart.
    Charts(Charts),
    /// A figure that is a sequence, whose participants are in the sequence and not among
    /// [`FigureParts::boxes`](crate::figure::FigureParts::boxes).
    Sequence(Box<Sequence>),
    /// A figure that is a timeline, which has no boxes: a kind of chart with a place of its own.
    Timeline(Box<Timeline>),
}
