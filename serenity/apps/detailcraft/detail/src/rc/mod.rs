//! DetailCraft's reinforced-concrete helpers, ported from `app/rc/` (0.9 RC.1, 0.14 MW.501/MW.586): bar geometry
//! (`bars.js`), setback rules (`setout.js`), bar marks and the bending schedule (`schedule.js`), and lap placement
//! (`laps.js`). Pure and DOM-free, millimetres.

pub mod aci318;
pub mod anchorage;
pub mod bars;
pub mod elements;
pub mod laps;
pub mod loose;
pub mod mesh;
pub mod schedule;
pub mod section;
pub mod setout;
