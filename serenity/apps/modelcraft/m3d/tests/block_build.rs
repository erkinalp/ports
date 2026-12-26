//! JS-oracle tests for `cc_m3d::block_build` (block-build.js at tag modelcraft-v0.16.0, run under Node v26): fillGrid
//! on a cell grid, blocksTris (rectangles, pieces, touching), layBricks (courses, bond, cuts, stacked joints,
//! counts), openTops, brickTris with studs and open tops, studPrisms / courseTris and the counts text. Expected
//! values are the Node output (`ORACLE`).

use cc_m3d::block_build::*;
use serde_json::{Value, json};
use std::sync::OnceLock;

const ORACLE: &str = r#"{"cube_default":{"ok":true,"nx":1,"ny":1,"nz":1,"origin":[0,0,0],"cell":[1,1,1],"filled":1,"bits":[1]},"cube_half":{"ok":true,"nx":2,"ny":2,"nz":2,"origin":[0,0,0],"cell":[0.5,0.5,0.5],"filled":8,"bits":[1,1,1,1,1,1,1,1]},"cube_half_origin":{"ok":true,"nx":3,"ny":3,"nz":3,"origin":[-0.25,-0.25,-0.25],"cell":[0.5,0.5,0.5],"filled":8,"bits":[1,1,0,1,1,0,0,0,0,1,1,0,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0]},"too_many":{"ok":false,"code":"too-many","factor":1.5000000015000001,"cell":[1.5000000015000001,1.5000000015000001,1.5000000015000001],"cells":[300,1,1]},"empty_tris":{"ok":false,"code":"empty"},"empty_cell":{"ok":false,"code":"empty"},"union":{"ok":true,"nx":3,"ny":1,"nz":1,"origin":[0,0,0],"cell":[1,1,1],"filled":3,"bits":[1,1,1]},"lshape":{"ok":true,"nx":2,"ny":2,"nz":1,"origin":[0,0,0],"cell":[1,1,1],"filled":3,"bits":[1,1,1,0]},"wall":{"ok":true,"nx":6,"ny":1,"nz":2,"origin":[0,0,0],"cell":[1,1,1],"filled":12,"bits":[1,1,1,1,1,1,1,1,1,1,1,1]},"wall_y":{"ok":true,"nx":1,"ny":6,"nz":2,"origin":[0,0,0],"cell":[1,1,1],"filled":12,"bits":[1,1,1,1,1,1,1,1,1,1,1,1]},"slab":{"ok":true,"nx":6,"ny":4,"nz":1,"origin":[0,0,0],"cell":[1,1,1],"filled":24,"bits":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1]},"s4":{"ok":true,"nx":4,"ny":2,"nz":2,"origin":[0,0,0],"cell":[1,1,1],"filled":16,"bits":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1]},"lay_wall":{"bricks":[{"i":0,"j":0,"k":0,"w":1,"l":6,"dir":"x"},{"i":0,"j":0,"k":1,"w":1,"l":6,"dir":"x"}],"counts":[{"w":1,"l":6,"n":2}],"stats":{"stackedJoints":0,"bricks":2,"courses":2}},"lay_wall_text":"1 × 6: 2","lay_wall_csv":"width,length,count\n1,6,2\n","lay_wall_tops":[[false,false,false,false,false,false],[true,true,true,true,true,true]],"lay_wall_y":{"bricks":[{"i":0,"j":0,"k":0,"w":1,"l":6,"dir":"y"},{"i":0,"j":0,"k":1,"w":1,"l":6,"dir":"y"}],"counts":[{"w":1,"l":6,"n":2}],"stats":{"stackedJoints":0,"bricks":2,"courses":2}},"lay_wall_y_tops":[[false,false,false,false,false,false],[true,true,true,true,true,true]],"lay_wall_custom":{"bricks":[{"i":0,"j":0,"k":0,"w":1,"l":3,"dir":"x"},{"i":3,"j":0,"k":0,"w":1,"l":3,"dir":"x"},{"i":0,"j":0,"k":1,"w":1,"l":2,"dir":"x"},{"i":2,"j":0,"k":1,"w":1,"l":3,"dir":"x"},{"i":5,"j":0,"k":1,"w":1,"l":1,"dir":"x"}],"counts":[{"w":1,"l":3,"n":3},{"w":1,"l":2,"n":1},{"w":1,"l":1,"n":1}],"stats":{"stackedJoints":0,"bricks":5,"courses":2}},"lay_slab":{"bricks":[{"i":0,"j":0,"k":0,"w":2,"l":6,"dir":"x"},{"i":0,"j":2,"k":0,"w":2,"l":6,"dir":"x"}],"counts":[{"w":2,"l":6,"n":2}],"stats":{"stackedJoints":0,"bricks":2,"courses":1}},"lay_s4c":{"bricks":[{"i":0,"j":0,"k":0,"w":1,"l":3,"dir":"x"},{"i":3,"j":0,"k":0,"w":1,"l":1,"dir":"x"},{"i":0,"j":1,"k":0,"w":1,"l":3,"dir":"x"},{"i":3,"j":1,"k":0,"w":1,"l":1,"dir":"x"},{"i":0,"j":0,"k":1,"w":1,"l":2,"dir":"y"},{"i":1,"j":0,"k":1,"w":1,"l":2,"dir":"y"},{"i":2,"j":0,"k":1,"w":1,"l":2,"dir":"y"},{"i":3,"j":0,"k":1,"w":1,"l":2,"dir":"y"}],"counts":[{"w":1,"l":3,"n":2},{"w":1,"l":2,"n":4},{"w":1,"l":1,"n":2}],"stats":{"stackedJoints":2,"bricks":8,"courses":2}},"lay_s4c_text":"1 × 3: 2\n1 × 2: 4\n1 × 1: 2","lay_s4c_csv":"width,length,count\n1,3,2\n1,2,4\n1,1,2\n","diag":{"touching":2,"pieces":[[1,0,0,0],[0,0,0,1]]},"diag_blocks":{"tris":[[[1,0,0],[1,1,0],[1,1,1]],[[1,0,0],[1,1,1],[1,0,1]],[[0,0,1],[0,1,1],[0,1,0]],[[0,0,1],[0,1,0],[0,0,0]],[[0,1,0],[0,1,1],[1,1,1]],[[0,1,0],[1,1,1],[1,1,0]],[[1,0,0],[1,0,1],[0,0,1]],[[1,0,0],[0,0,1],[0,0,0]],[[0,0,1],[1,0,1],[1,1,1]],[[0,0,1],[1,1,1],[0,1,1]],[[0,1,0],[1,1,0],[1,0,0]],[[0,1,0],[1,0,0],[0,0,0]],[[2,1,0],[2,2,0],[2,2,1]],[[2,1,0],[2,2,1],[2,1,1]],[[1,1,1],[1,2,1],[1,2,0]],[[1,1,1],[1,2,0],[1,1,0]],[[1,2,0],[1,2,1],[2,2,1]],[[1,2,0],[2,2,1],[2,2,0]],[[2,1,0],[2,1,1],[1,1,1]],[[2,1,0],[1,1,1],[1,1,0]],[[1,1,1],[2,1,1],[2,2,1]],[[1,1,1],[2,2,1],[1,2,1]],[[1,2,0],[2,2,0],[2,1,0]],[[1,2,0],[2,1,0],[1,1,0]]],"pieces":[12,12],"touching":2,"rects":12},"face":{"touching":0,"pieces":[[1,1]]},"corner":{"touching":1,"pieces":2},"box_blocks":{"tris":[[[2,0,0],[2,1,0],[2,1,1]],[[2,0,0],[2,1,1],[2,0,1]],[[0,0,1],[0,1,1],[0,1,0]],[[0,0,1],[0,1,0],[0,0,0]],[[0,1,0],[0,1,1],[2,1,1]],[[0,1,0],[2,1,1],[2,1,0]],[[2,0,0],[2,0,1],[0,0,1]],[[2,0,0],[0,0,1],[0,0,0]],[[0,0,1],[2,0,1],[2,1,1]],[[0,0,1],[2,1,1],[0,1,1]],[[0,1,0],[2,1,0],[2,0,0]],[[0,1,0],[2,0,0],[0,0,0]]],"pieces":[12],"touching":0,"rects":6},"l_blocks":{"tris":[[[1,1,0],[1,2,0],[1,2,1]],[[1,1,0],[1,2,1],[1,1,1]],[[2,0,0],[2,1,0],[2,1,1]],[[2,0,0],[2,1,1],[2,0,1]],[[0,1,0.5],[0,0,1],[0,1,1]],[[0,1,0.5],[0,1,1],[0,2,1]],[[0,1,0.5],[0,2,1],[0,2,0]],[[0,1,0.5],[0,2,0],[0,1,0]],[[0,1,0.5],[0,1,0],[0,0,0]],[[0,1,0.5],[0,0,0],[0,0,1]],[[1,1,0],[1,1,1],[2,1,1]],[[1,1,0],[2,1,1],[2,1,0]],[[0,2,0],[0,2,1],[1,2,1]],[[0,2,0],[1,2,1],[1,2,0]],[[2,0,0],[2,0,1],[0,0,1]],[[2,0,0],[0,0,1],[0,0,0]],[[1,0.5,1],[0,0,1],[2,0,1]],[[1,0.5,1],[2,0,1],[2,1,1]],[[1,0.5,1],[2,1,1],[1,1,1]],[[1,0.5,1],[1,1,1],[0,1,1]],[[1,0.5,1],[0,1,1],[0,0,1]],[[0,1,1],[1,1,1],[1,2,1]],[[0,1,1],[1,2,1],[0,2,1]],[[1,0.5,0],[0,1,0],[1,1,0]],[[1,0.5,0],[1,1,0],[2,1,0]],[[1,0.5,0],[2,1,0],[2,0,0]],[[1,0.5,0],[2,0,0],[0,0,0]],[[1,0.5,0],[0,0,0],[0,1,0]],[[0,2,0],[1,2,0],[1,1,0]],[[0,2,0],[1,1,0],[0,1,0]]],"pieces":[30],"touching":0,"rects":10},"blk_wall":{"tris":[[[6,0,0],[6,1,0],[6,1,2]],[[6,0,0],[6,1,2],[6,0,2]],[[0,0,2],[0,1,2],[0,1,0]],[[0,0,2],[0,1,0],[0,0,0]],[[0,1,0],[0,1,2],[6,1,2]],[[0,1,0],[6,1,2],[6,1,0]],[[6,0,0],[6,0,2],[0,0,2]],[[6,0,0],[0,0,2],[0,0,0]],[[0,0,2],[6,0,2],[6,1,2]],[[0,0,2],[6,1,2],[0,1,2]],[[0,1,0],[6,1,0],[6,0,0]],[[0,1,0],[6,0,0],[0,0,0]]],"pieces":[12],"touching":0,"rects":6},"brickA_sides4":[[[0,0,0],[0,8,0],[8,8,0]],[[0,0,0],[8,8,0],[8,0,0]],[[8,0,9.6],[8,8,9.6],[6.4,4,9.6]],[[6.4,4,9.6],[8,8,9.6],[4,6.4,9.6]],[[8,8,9.6],[0,8,9.6],[4,6.4,9.6]],[[4,6.4,9.6],[0,8,9.6],[1.6,4,9.6]],[[0,8,9.6],[0,0,9.6],[1.6,4,9.6]],[[1.6,4,9.6],[0,0,9.6],[3.9999999999999996,1.6,9.6]],[[0,0,9.6],[8,0,9.6],[3.9999999999999996,1.6,9.6]],[[3.9999999999999996,1.6,9.6],[8,0,9.6],[6.4,4,9.6]],[[6.4,4,9.6],[4,6.4,9.6],[4,6.4,11.299999999999999]],[[6.4,4,9.6],[4,6.4,11.299999999999999],[6.4,4,11.299999999999999]],[[4,6.4,9.6],[1.6,4,9.6],[1.6,4,11.299999999999999]],[[4,6.4,9.6],[1.6,4,11.299999999999999],[4,6.4,11.299999999999999]],[[1.6,4,9.6],[3.9999999999999996,1.6,9.6],[3.9999999999999996,1.6,11.299999999999999]],[[1.6,4,9.6],[3.9999999999999996,1.6,11.299999999999999],[1.6,4,11.299999999999999]],[[3.9999999999999996,1.6,9.6],[6.4,4,9.6],[6.4,4,11.299999999999999]],[[3.9999999999999996,1.6,9.6],[6.4,4,11.299999999999999],[3.9999999999999996,1.6,11.299999999999999]],[[6.4,4,11.299999999999999],[4,6.4,11.299999999999999],[1.6,4,11.299999999999999]],[[6.4,4,11.299999999999999],[1.6,4,11.299999999999999],[3.9999999999999996,1.6,11.299999999999999]],[[8,0,0],[8,8,0],[16,8,0]],[[8,0,0],[16,8,0],[16,0,0]],[[8,0,9.6],[16,0,9.6],[16,8,9.6]],[[8,0,9.6],[16,8,9.6],[8,8,9.6]],[[0,0,0],[8,0,0],[8,0,9.6]],[[0,0,0],[8,0,9.6],[0,0,9.6]],[[8,8,0],[0,8,0],[0,8,9.6]],[[8,8,0],[0,8,9.6],[8,8,9.6]],[[8,0,0],[16,0,0],[16,0,9.6]],[[8,0,0],[16,0,9.6],[8,0,9.6]],[[16,8,0],[8,8,0],[8,8,9.6]],[[16,8,0],[8,8,9.6],[16,8,9.6]],[[16,0,0],[16,8,0],[16,8,9.6]],[[16,0,0],[16,8,9.6],[16,0,9.6]],[[0,8,0],[0,0,0],[0,0,9.6]],[[0,8,0],[0,0,9.6],[0,8,9.6]]],"brickA_default_n":116,"brickA_closed_tops_n":20,"brickA_no_stud_n":20,"brickA_fn":36,"brickB_n":116,"brickB_first":[[[8,16,9.6],[8,24,9.6],[16,24,9.6]],[[8,16,9.6],[16,24,9.6],[16,16,9.6]],[[16,16,19.2],[16,24,19.2],[14.4,20,19.2]]],"brickB_vol":1287.551999999999,"course0":{"n":12,"pieces":[12],"touching":0},"course1":{"n":276,"pieces":[12],"touching":0},"studprisms0":[],"studprisms1_s4":[[[6.4,4,19.189799999999998],[4,6.4,19.189799999999998],[4,6.4,20.9]],[[6.4,4,19.189799999999998],[4,6.4,20.9],[6.4,4,20.9]],[[4,6.4,19.189799999999998],[1.6,4,19.189799999999998],[1.6,4,20.9]],[[4,6.4,19.189799999999998],[1.6,4,20.9],[4,6.4,20.9]],[[1.6,4,19.189799999999998],[3.9999999999999996,1.6,19.189799999999998],[3.9999999999999996,1.6,20.9]],[[1.6,4,19.189799999999998],[3.9999999999999996,1.6,20.9],[1.6,4,20.9]],[[3.9999999999999996,1.6,19.189799999999998],[6.4,4,19.189799999999998],[6.4,4,20.9]],[[3.9999999999999996,1.6,19.189799999999998],[6.4,4,20.9],[3.9999999999999996,1.6,20.9]],[[6.4,4,20.9],[4,6.4,20.9],[1.6,4,20.9]],[[6.4,4,19.189799999999998],[1.6,4,19.189799999999998],[4,6.4,19.189799999999998]],[[6.4,4,20.9],[1.6,4,20.9],[3.9999999999999996,1.6,20.9]],[[6.4,4,19.189799999999998],[3.9999999999999996,1.6,19.189799999999998],[1.6,4,19.189799999999998]],[[14.4,4,19.189799999999998],[12,6.4,19.189799999999998],[12,6.4,20.9]],[[14.4,4,19.189799999999998],[12,6.4,20.9],[14.4,4,20.9]],[[12,6.4,19.189799999999998],[9.6,4,19.189799999999998],[9.6,4,20.9]],[[12,6.4,19.189799999999998],[9.6,4,20.9],[12,6.4,20.9]],[[9.6,4,19.189799999999998],[12,1.6,19.189799999999998],[12,1.6,20.9]],[[9.6,4,19.189799999999998],[12,1.6,20.9],[9.6,4,20.9]],[[12,1.6,19.189799999999998],[14.4,4,19.189799999999998],[14.4,4,20.9]],[[12,1.6,19.189799999999998],[14.4,4,20.9],[12,1.6,20.9]],[[14.4,4,20.9],[12,6.4,20.9],[9.6,4,20.9]],[[14.4,4,19.189799999999998],[9.6,4,19.189799999999998],[12,6.4,19.189799999999998]],[[14.4,4,20.9],[9.6,4,20.9],[12,1.6,20.9]],[[14.4,4,19.189799999999998],[12,1.6,19.189799999999998],[9.6,4,19.189799999999998]],[[22.4,4,19.189799999999998],[20,6.4,19.189799999999998],[20,6.4,20.9]],[[22.4,4,19.189799999999998],[20,6.4,20.9],[22.4,4,20.9]],[[20,6.4,19.189799999999998],[17.6,4,19.189799999999998],[17.6,4,20.9]],[[20,6.4,19.189799999999998],[17.6,4,20.9],[20,6.4,20.9]],[[17.6,4,19.189799999999998],[20,1.6,19.189799999999998],[20,1.6,20.9]],[[17.6,4,19.189799999999998],[20,1.6,20.9],[17.6,4,20.9]],[[20,1.6,19.189799999999998],[22.4,4,19.189799999999998],[22.4,4,20.9]],[[20,1.6,19.189799999999998],[22.4,4,20.9],[20,1.6,20.9]],[[22.4,4,20.9],[20,6.4,20.9],[17.6,4,20.9]],[[22.4,4,19.189799999999998],[17.6,4,19.189799999999998],[20,6.4,19.189799999999998]],[[22.4,4,20.9],[17.6,4,20.9],[20,1.6,20.9]],[[22.4,4,19.189799999999998],[20,1.6,19.189799999999998],[17.6,4,19.189799999999998]],[[30.4,4,19.189799999999998],[28,6.4,19.189799999999998],[28,6.4,20.9]],[[30.4,4,19.189799999999998],[28,6.4,20.9],[30.4,4,20.9]],[[28,6.4,19.189799999999998],[25.6,4,19.189799999999998],[25.6,4,20.9]],[[28,6.4,19.189799999999998],[25.6,4,20.9],[28,6.4,20.9]],[[25.6,4,19.189799999999998],[28,1.6,19.189799999999998],[28,1.6,20.9]],[[25.6,4,19.189799999999998],[28,1.6,20.9],[25.6,4,20.9]],[[28,1.6,19.189799999999998],[30.4,4,19.189799999999998],[30.4,4,20.9]],[[28,1.6,19.189799999999998],[30.4,4,20.9],[28,1.6,20.9]],[[30.4,4,20.9],[28,6.4,20.9],[25.6,4,20.9]],[[30.4,4,19.189799999999998],[25.6,4,19.189799999999998],[28,6.4,19.189799999999998]],[[30.4,4,20.9],[25.6,4,20.9],[28,1.6,20.9]],[[30.4,4,19.189799999999998],[28,1.6,19.189799999999998],[25.6,4,19.189799999999998]],[[38.4,4,19.189799999999998],[36,6.4,19.189799999999998],[36,6.4,20.9]],[[38.4,4,19.189799999999998],[36,6.4,20.9],[38.4,4,20.9]],[[36,6.4,19.189799999999998],[33.6,4,19.189799999999998],[33.6,4,20.9]],[[36,6.4,19.189799999999998],[33.6,4,20.9],[36,6.4,20.9]],[[33.6,4,19.189799999999998],[36,1.6,19.189799999999998],[36,1.6,20.9]],[[33.6,4,19.189799999999998],[36,1.6,20.9],[33.6,4,20.9]],[[36,1.6,19.189799999999998],[38.4,4,19.189799999999998],[38.4,4,20.9]],[[36,1.6,19.189799999999998],[38.4,4,20.9],[36,1.6,20.9]],[[38.4,4,20.9],[36,6.4,20.9],[33.6,4,20.9]],[[38.4,4,19.189799999999998],[33.6,4,19.189799999999998],[36,6.4,19.189799999999998]],[[38.4,4,20.9],[33.6,4,20.9],[36,1.6,20.9]],[[38.4,4,19.189799999999998],[36,1.6,19.189799999999998],[33.6,4,19.189799999999998]],[[46.4,4,19.189799999999998],[44,6.4,19.189799999999998],[44,6.4,20.9]],[[46.4,4,19.189799999999998],[44,6.4,20.9],[46.4,4,20.9]],[[44,6.4,19.189799999999998],[41.6,4,19.189799999999998],[41.6,4,20.9]],[[44,6.4,19.189799999999998],[41.6,4,20.9],[44,6.4,20.9]],[[41.6,4,19.189799999999998],[44,1.6,19.189799999999998],[44,1.6,20.9]],[[41.6,4,19.189799999999998],[44,1.6,20.9],[41.6,4,20.9]],[[44,1.6,19.189799999999998],[46.4,4,19.189799999999998],[46.4,4,20.9]],[[44,1.6,19.189799999999998],[46.4,4,20.9],[44,1.6,20.9]],[[46.4,4,20.9],[44,6.4,20.9],[41.6,4,20.9]],[[46.4,4,19.189799999999998],[41.6,4,19.189799999999998],[44,6.4,19.189799999999998]],[[46.4,4,20.9],[41.6,4,20.9],[44,1.6,20.9]],[[46.4,4,19.189799999999998],[44,1.6,19.189799999999998],[41.6,4,19.189799999999998]]],"course0_s4":[[[2,0,0],[2,1,0],[2,1,1]],[[2,0,0],[2,1,1],[2,0,1]],[[0,0,1],[0,1,1],[0,1,0]],[[0,0,1],[0,1,0],[0,0,0]],[[0,1,0],[0,1,1],[2,1,1]],[[0,1,0],[2,1,1],[2,1,0]],[[2,0,0],[2,0,1],[0,0,1]],[[2,0,0],[0,0,1],[0,0,0]],[[0,0,1],[2,0,1],[2,1,1]],[[0,0,1],[2,1,1],[0,1,1]],[[0,1,0],[2,1,0],[2,0,0]],[[0,1,0],[2,0,0],[0,0,0]],[[6.4,4,9.5898],[4,6.4,9.5898],[4,6.4,11.299999999999999]],[[6.4,4,9.5898],[4,6.4,11.299999999999999],[6.4,4,11.299999999999999]],[[4,6.4,9.5898],[1.6,4,9.5898],[1.6,4,11.299999999999999]],[[4,6.4,9.5898],[1.6,4,11.299999999999999],[4,6.4,11.299999999999999]],[[1.6,4,9.5898],[3.9999999999999996,1.6,9.5898],[3.9999999999999996,1.6,11.299999999999999]],[[1.6,4,9.5898],[3.9999999999999996,1.6,11.299999999999999],[1.6,4,11.299999999999999]],[[3.9999999999999996,1.6,9.5898],[6.4,4,9.5898],[6.4,4,11.299999999999999]],[[3.9999999999999996,1.6,9.5898],[6.4,4,11.299999999999999],[3.9999999999999996,1.6,11.299999999999999]],[[6.4,4,11.299999999999999],[4,6.4,11.299999999999999],[1.6,4,11.299999999999999]],[[6.4,4,9.5898],[1.6,4,9.5898],[4,6.4,9.5898]],[[6.4,4,11.299999999999999],[1.6,4,11.299999999999999],[3.9999999999999996,1.6,11.299999999999999]],[[6.4,4,9.5898],[3.9999999999999996,1.6,9.5898],[1.6,4,9.5898]],[[14.4,4,9.5898],[12,6.4,9.5898],[12,6.4,11.299999999999999]],[[14.4,4,9.5898],[12,6.4,11.299999999999999],[14.4,4,11.299999999999999]],[[12,6.4,9.5898],[9.6,4,9.5898],[9.6,4,11.299999999999999]],[[12,6.4,9.5898],[9.6,4,11.299999999999999],[12,6.4,11.299999999999999]],[[9.6,4,9.5898],[12,1.6,9.5898],[12,1.6,11.299999999999999]],[[9.6,4,9.5898],[12,1.6,11.299999999999999],[9.6,4,11.299999999999999]],[[12,1.6,9.5898],[14.4,4,9.5898],[14.4,4,11.299999999999999]],[[12,1.6,9.5898],[14.4,4,11.299999999999999],[12,1.6,11.299999999999999]],[[14.4,4,11.299999999999999],[12,6.4,11.299999999999999],[9.6,4,11.299999999999999]],[[14.4,4,9.5898],[9.6,4,9.5898],[12,6.4,9.5898]],[[14.4,4,11.299999999999999],[9.6,4,11.299999999999999],[12,1.6,11.299999999999999]],[[14.4,4,9.5898],[12,1.6,9.5898],[9.6,4,9.5898]]],"course1_s4_n":84}"#;

fn oracle(key: &str) -> Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    let v = PARSED.get_or_init(|| serde_json::from_str(ORACLE).unwrap());
    v[key].clone()
}

fn num_close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs()))
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => num_close(x.as_f64().unwrap(), y.as_f64().unwrap()),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

fn expect(actual: &Value, key: &str) {
    let want = oracle(key);
    assert!(same(actual, &want), "oracle {key}\n  got:  {actual}\n  want: {want}");
}

fn p3_json(p: P3) -> Value {
    json!([p[0], p[1], p[2]])
}

fn tri_json(t: &Tri) -> Value {
    json!([p3_json(t[0]), p3_json(t[1]), p3_json(t[2])])
}

fn tris_json(ts: &[Tri]) -> Value {
    Value::Array(ts.iter().map(tri_json).collect())
}

// an outward-wound box, the same helper the Node oracle used
fn box_tris(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) -> Vec<Tri> {
    let q = |a: P3, b: P3, c: P3, d: P3, out: &mut Vec<Tri>| {
        out.push([a, b, c]);
        out.push([a, c, d]);
    };
    let p = |x: f64, y: f64, z: f64| -> P3 { [x, y, z] };
    let mut t = Vec::new();
    q(p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0), &mut t);
    q(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1), &mut t);
    q(p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1), &mut t);
    q(p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0), &mut t);
    q(p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0), &mut t);
    q(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1), &mut t);
    t
}

fn grid_json(r: &FillResult) -> Value {
    match r {
        FillResult::Empty => json!({"ok": false, "code": "empty"}),
        FillResult::TooMany { factor, cell, cells } => json!({
            "ok": false, "code": "too-many", "factor": *factor,
            "cell": [cell[0], cell[1], cell[2]], "cells": [cells[0], cells[1], cells[2]],
        }),
        FillResult::Grid(g) => json!({
            "ok": true, "nx": g.nx, "ny": g.ny, "nz": g.nz,
            "origin": [g.origin[0], g.origin[1], g.origin[2]],
            "cell": [g.cell[0], g.cell[1], g.cell[2]],
            "filled": g.filled, "bits": g.bits,
        }),
    }
}

fn as_grid(r: FillResult) -> Grid {
    match r {
        FillResult::Grid(g) => g,
        other => panic!("expected a grid, got {other:?}"),
    }
}

// a synthetic grid directly from its bits, as the Node oracle built it
fn mk_grid(nx: usize, ny: usize, nz: usize, filled: &[(usize, usize, usize)]) -> Grid {
    let mut bits = vec![0u8; nx * ny * nz];
    for &(i, j, k) in filled {
        bits[i + nx * (j + ny * k)] = 1;
    }
    Grid { nx, ny, nz, origin: [0.0, 0.0, 0.0], cell: [1.0, 1.0, 1.0], bits, filled: filled.len() }
}

fn blocks_json(b: &BlocksTris) -> Value {
    json!({
        "tris": tris_json(&b.tris),
        "pieces": b.pieces.iter().map(|p| p.len()).collect::<Vec<_>>(),
        "touching": b.touching, "rects": b.rects,
    })
}

fn brick_json(b: &Brick) -> Value {
    json!({"i": b.i, "j": b.j, "k": b.k, "w": b.w, "l": b.l, "dir": b.dir})
}

fn counts_json(counts: &[BrickCount]) -> Value {
    Value::Array(counts.iter().map(|c| json!({"w": c.w, "l": c.l, "n": c.n})).collect())
}

fn lay_json(r: &LayResult) -> Value {
    json!({
        "bricks": r.bricks.iter().map(brick_json).collect::<Vec<_>>(),
        "counts": counts_json(&r.counts),
        "stats": {"stackedJoints": r.stats.stacked_joints, "bricks": r.stats.bricks, "courses": r.stats.courses},
    })
}

fn volume(tris: &[Tri]) -> f64 {
    let mut v = 0.0;
    for [a, b, c] in tris {
        v += (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
    }
    v
}

#[test]
fn fill_grid_cube_options_and_errors() {
    assert_eq!(MAX_CELLS, 200);
    let cube = box_tris(0.0, 1.0, 0.0, 1.0, 0.0, 1.0);
    expect(&grid_json(&fill_grid(&cube, &FillOpts::default())), "cube_default");
    let half = FillOpts { cell: Some([0.5, 0.5, 0.5]), origin: None };
    let g = as_grid(fill_grid(&cube, &half));
    assert_eq!((g.nx, g.ny, g.nz, g.filled), (2, 2, 2, 8));
    expect(&grid_json(&fill_grid(&cube, &half)), "cube_half");
    let off = FillOpts { cell: Some([0.5, 0.5, 0.5]), origin: Some([-0.25, -0.25, -0.25]) };
    expect(&grid_json(&fill_grid(&cube, &off)), "cube_half_origin");
    // too many cells: the scaled cell and the factor
    let big = box_tris(0.0, 300.0, 0.0, 1.0, 0.0, 1.0);
    let tm = fill_grid(&big, &FillOpts::default());
    assert!(matches!(tm, FillResult::TooMany { .. }));
    expect(&grid_json(&tm), "too_many");
    // no triangles, or a cell that is not positive: empty
    assert_eq!(fill_grid(&[], &FillOpts::default()), FillResult::Empty);
    expect(&grid_json(&fill_grid(&[], &FillOpts::default())), "empty_tris");
    let bad = FillOpts { cell: Some([1.0, 0.0, 1.0]), origin: None };
    assert_eq!(fill_grid(&cube, &bad), FillResult::Empty);
    expect(&grid_json(&fill_grid(&cube, &bad)), "empty_cell");
    // overlapping solids fill as their union (the shared inner faces cancel in the winding)
    let mut union = box_tris(0.0, 2.0, 0.0, 1.0, 0.0, 1.0);
    union.extend(box_tris(1.0, 3.0, 0.0, 1.0, 0.0, 1.0));
    expect(&grid_json(&fill_grid(&union, &FillOpts::default())), "union");
    let mut l = box_tris(0.0, 2.0, 0.0, 1.0, 0.0, 1.0);
    l.extend(box_tris(0.0, 1.0, 0.0, 2.0, 0.0, 1.0));
    expect(&grid_json(&fill_grid(&l, &FillOpts::default())), "lshape");
}

#[test]
fn blocks_tris_rects_pieces_and_touching() {
    // two cells touching only along an edge: split into two pieces, the two cubes around the edge count
    let gd = mk_grid(2, 2, 1, &[(0, 0, 0), (1, 1, 0)]);
    assert_eq!(count_touching(&gd, None), 2);
    let pieces = piece_bits(&gd, None);
    let pieces_v = json!(pieces.iter().map(|b| b.iter().map(|x| *x as u64).collect::<Vec<_>>()).collect::<Vec<_>>());
    assert!(same(&pieces_v, &oracle("diag")["pieces"]), "oracle diag pieces: got {pieces_v}");
    let bd = blocks_tris(&gd, None);
    assert_eq!((bd.touching, bd.pieces.len(), bd.pieces.iter().map(|p| p.len()).collect::<Vec<_>>()), (2, 2, vec![12, 12]));
    expect(&blocks_json(&bd), "diag_blocks");
    // face-touching cells are one piece, nothing touches at an edge
    let gf = mk_grid(2, 1, 1, &[(0, 0, 0), (1, 0, 0)]);
    assert_eq!(count_touching(&gf, None), 0);
    assert_eq!(piece_bits(&gf, None), vec![vec![1, 1]]);
    expect(&json!({"touching": count_touching(&gf, None), "pieces": piece_bits(&gf, None)}), "face");
    // corner-touching cells: two pieces, one corner
    let gc = mk_grid(2, 2, 2, &[(0, 0, 0), (1, 1, 1)]);
    assert_eq!(count_touching(&gc, None), 1);
    assert_eq!(piece_bits(&gc, None).len(), 2);
    expect(&json!({"touching": count_touching(&gc, None), "pieces": piece_bits(&gc, None).len()}), "corner");
    // a 2×1×1 box: six rectangles, twelve triangles, one piece
    let bb = blocks_tris(&gf, None);
    assert_eq!((bb.rects, bb.tris.len(), bb.pieces.len(), bb.touching), (6, 12, 1, 0));
    expect(&blocks_json(&bb), "box_blocks");
    // an L in one layer: rectangles merge, the concave corner splits the side into five triangles
    let gl = mk_grid(2, 2, 1, &[(0, 0, 0), (1, 0, 0), (0, 1, 0)]);
    let bl = blocks_tris(&gl, None);
    assert_eq!((bl.rects, bl.tris.len(), bl.pieces.len()), (10, 30, 1));
    expect(&blocks_json(&bl), "l_blocks");
}

#[test]
fn lay_bricks_wall_and_slab() {
    assert_eq!(BRICK_DEFAULTS, BrickDefaults { pitch: 8.0, course: 9.6, stud: Stud { d: 4.8, h: 1.7 } });
    // a wall six cells wide, one deep, two courses
    let gw = as_grid(fill_grid(&box_tris(0.0, 6.0, 0.0, 1.0, 0.0, 2.0), &FillOpts::default()));
    expect(&grid_json(&FillResult::Grid(gw.clone())), "wall");
    let lw = lay_bricks(&gw, None, None);
    assert_eq!((lw.bricks.len(), lw.stats.bricks, lw.stats.courses, lw.stats.stacked_joints), (2, 2, 2, 0));
    expect(&lay_json(&lw), "lay_wall");
    expect(&json!(lw.bricks.iter().map(|b| open_tops(&gw, b)).collect::<Vec<_>>()), "lay_wall_tops");
    expect(&Value::String(counts_text(&lw.counts)), "lay_wall_text");
    expect(&Value::String(counts_csv(&lw.counts)), "lay_wall_csv");
    // the wall turned along Y: the courses run along Y
    let gwy = as_grid(fill_grid(&box_tris(0.0, 1.0, 0.0, 6.0, 0.0, 2.0), &FillOpts::default()));
    expect(&grid_json(&FillResult::Grid(gwy.clone())), "wall_y");
    let lwy = lay_bricks(&gwy, None, None);
    assert_eq!(lwy.bricks[0].dir, "y");
    expect(&lay_json(&lwy), "lay_wall_y");
    expect(&json!(lwy.bricks.iter().map(|b| open_tops(&gwy, b)).collect::<Vec<_>>()), "lay_wall_y_tops");
    // a custom sheet: widths 1 (single-cell walls), lengths 3, 2, 1
    expect(&lay_json(&lay_bricks(&gw, Some(&[1]), Some(&[3, 2, 1]))), "lay_wall_custom");
    // a slab 6×4×1: two 2-wide bricks per course
    let gs = as_grid(fill_grid(&box_tris(0.0, 6.0, 0.0, 4.0, 0.0, 1.0), &FillOpts::default()));
    expect(&grid_json(&FillResult::Grid(gs.clone())), "slab");
    let ls = lay_bricks(&gs, None, None);
    assert_eq!((ls.bricks.len(), ls.stats.courses, ls.stats.stacked_joints), (2, 1, 0));
    expect(&lay_json(&ls), "lay_slab");
    // a 4×2×2 block with widths 1 and lengths 3, 2, 1: mixed course directions and stacked joints
    let g4 = as_grid(fill_grid(&box_tris(0.0, 4.0, 0.0, 2.0, 0.0, 2.0), &FillOpts::default()));
    expect(&grid_json(&FillResult::Grid(g4.clone())), "s4");
    let l4 = lay_bricks(&g4, Some(&[1]), Some(&[3, 2, 1]));
    assert_eq!((l4.stats.bricks, l4.stats.stacked_joints, l4.counts.len()), (8, 2, 3));
    assert_eq!(l4.bricks[0].dir, "x");
    assert_eq!(l4.bricks[4].dir, "y");
    assert_eq!((l4.counts[0].w, l4.counts[0].l, l4.counts[0].n), (1, 3, 2));
    expect(&lay_json(&l4), "lay_s4c");
    expect(&Value::String(counts_text(&l4.counts)), "lay_s4c_text");
    expect(&Value::String(counts_csv(&l4.counts)), "lay_s4c_csv");
}

#[test]
fn brick_tris_studs_and_open_tops() {
    let brick_a = Brick { i: 0, j: 0, k: 0, w: 1, l: 2, dir: "x" };
    let stud = Stud { d: 4.8, h: 1.7 };
    // studs on the first cell only, four sides: the whole triangle list matches Node
    let open = [true, false];
    let opts = BrickOpts {
        pitch: Some(8.0),
        course: Some(9.6),
        stud: Some(stud),
        stud_sides: Some(4),
        open_top: Some(OpenTop::Cells(&open)),
        ..Default::default()
    };
    let tris = brick_tris(&brick_a, &opts);
    assert_eq!(tris.len(), 36);
    expect(&tris_json(&tris), "brickA_sides4");
    // defaults: both cells studded (12 sides each), closed tops, and a zero diameter
    assert_eq!(brick_tris(&brick_a, &BrickOpts::default()).len(), 116);
    let closed = [false, false];
    let opt_closed = BrickOpts { open_top: Some(OpenTop::Cells(&closed)), ..Default::default() };
    assert_eq!(brick_tris(&brick_a, &opt_closed).len(), 20);
    let opt_zero = BrickOpts { stud: Some(Stud { d: 0.0, h: 1.7 }), ..Default::default() };
    assert_eq!(brick_tris(&brick_a, &opt_zero).len(), 20);
    // the openTop callback: a === 0 && b === 0
    let f = |a: usize, b: usize| a == 0 && b == 0;
    let opt_fn = BrickOpts { stud_sides: Some(4), open_top: Some(OpenTop::Fn(&f)), ..Default::default() };
    assert_eq!(brick_tris(&brick_a, &opt_fn).len(), 36);
    // a 2-wide, 1-long brick along Y, offset by its cell and course: the closed mesh's volume
    let brick_b = Brick { i: 1, j: 2, k: 1, w: 2, l: 1, dir: "y" };
    let tb = brick_tris(&brick_b, &BrickOpts::default());
    assert_eq!(tb.len(), 116);
    assert!(num_close(volume(&tb), oracle("brickB_vol").as_f64().unwrap()));
    let first = brick_tris(&brick_b, &BrickOpts { stud_sides: Some(4), ..Default::default() });
    expect(&tris_json(&first[..3]), "brickB_first");
}

#[test]
fn course_tris_and_stud_prisms() {
    let gw = as_grid(fill_grid(&box_tris(0.0, 6.0, 0.0, 1.0, 0.0, 2.0), &FillOpts::default()));
    let stud = Stud { d: 4.8, h: 1.7 };
    let opts = PrismOpts { pitch: 8.0, course: 9.6, stud, stud_sides: None, origin: Some(gw.origin) };
    // the bottom course has a filled cell above every top: no studs there
    let c0 = course_tris(&gw, 0, &opts);
    assert_eq!((c0.tris.len(), c0.touching, c0.pieces.len()), (12, 0, 1));
    expect(
        &json!({"n": c0.tris.len(), "pieces": c0.pieces.iter().map(|p| p.len()).collect::<Vec<_>>(), "touching": c0.touching}),
        "course0",
    );
    assert!(stud_prisms(&gw, 0, &opts).is_empty());
    expect(&tris_json(&stud_prisms(&gw, 0, &opts)), "studprisms0");
    // the top course: its outer faces plus one closed stud prism per cell (12 sides)
    let c1 = course_tris(&gw, 1, &opts);
    assert_eq!(c1.tris.len(), 276);
    expect(
        &json!({"n": c1.tris.len(), "pieces": c1.pieces.iter().map(|p| p.len()).collect::<Vec<_>>(), "touching": c1.touching}),
        "course1",
    );
    // four-sided studs: the prisms stand 0.6% of the stud height into the slab (z = 19.1898)
    let s4 = PrismOpts { stud_sides: Some(4), ..opts.clone() };
    expect(&tris_json(&stud_prisms(&gw, 1, &s4)), "studprisms1_s4");
    assert_eq!(course_tris(&gw, 1, &s4).tris.len(), 84);
    // a single course as merged outer faces plus its studs, four sides, from the cell origin
    let g2 = mk_grid(2, 1, 1, &[(0, 0, 0), (1, 0, 0)]);
    let o2 = PrismOpts { pitch: 8.0, course: 9.6, stud, stud_sides: Some(4), origin: None };
    let c2 = course_tris(&g2, 0, &o2);
    assert_eq!(c2.tris.len(), 36);
    expect(&tris_json(&c2.tris), "course0_s4");
}
