// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Native tests of the R1 appearance preset, legacy choices, and all equipment slots.
use super::test_room::TestRoom;
use crate::prelude::*;

const CLASSES: [&str; 9] = ["RVSOL", "RVWIZ", "RVHEA", "RVGNO", "RVELF", "RVMYS", "RVDWA", "RVHUB", "RVDRU"];
const EXPECTED: [[[&str; 8]; 16]; 9] = [
    [
        ["RVSOLH", "RVSOLE", "RVSOLM", "RVSOLC", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH2", "LKSOLE2", "LKSOLM2", "LKSOLC1", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH4", "LKSOLE4", "RVSOLM", "LKSOLC2", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH4", "LKSOLE4", "LKSOLM3", "LKSOLC2", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH4", "LKSOLE4", "RVSOLM", "LKSOLC3", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH4", "LKSOLE4", "LKSOLM6", "LKSOLC3", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH2", "LKSOLE2", "RVSOLM", "LKSOLC4", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH2", "LKSOLE2", "LKSOLM5", "LKSOLC4", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH1", "LKSOLE1", "RVSOLM", "", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH1", "LKSOLE1", "LKSOLM5", "", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH4", "LKSOLE4", "RVSOLM", "LKSOLC1", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH4", "LKSOLE4", "LKSOLM5", "LKSOLC1", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH4", "LKSOLE4", "LKSOLM6", "LKSOLC1", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH1", "LKSOLE1", "RVSOLM", "LKSOLCC", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH1", "LKSOLE1", "LKSOLM5", "LKSOLCC", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
        ["LKSOLH1", "LKSOLE1", "LKSOLM9", "LKSOLCC", "RVSOLT", "RVSOLA", "RVSOLL", "RVSOLF"],
    ],
    [
        ["RVWIZH", "RVWIZE", "RVWIZM", "RVWIZC", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH4", "LKWIZE4", "RVWIZM", "RVWIZC", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH4", "LKWIZE4", "RVWIZM", "LKWIZCD", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH1", "LKWIZE1", "LKWIZM0", "LKWIZCD", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH2L", "LKWIZE2", "LKWIZM0", "RVWIZC", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH3L", "LKWIZE3", "RVWIZM", "RVWIZC", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH3L", "LKWIZE3", "RVWIZM", "LKWIZCD", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH4L", "LKWIZE4", "LKWIZM0", "LKWIZCD", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH2", "LKWIZE2", "LKWIZM0", "RVWIZC", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH4", "LKWIZE4", "RVWIZM", "RVWIZC", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH3", "LKWIZE3", "RVWIZM", "LKWIZCD", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH1", "LKWIZE1", "LKWIZM0", "LKWIZCD", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH1L", "LKWIZE1", "LKWIZM0", "RVWIZC", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH3L", "LKWIZE3", "RVWIZM", "RVWIZC", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH2L", "LKWIZE2", "RVWIZM", "LKWIZCD", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
        ["LKWIZH4L", "LKWIZE4", "LKWIZM0", "LKWIZCD", "RVWIZT", "RVWIZA", "RVWIZL", "RVWIZF"],
    ],
    [
        ["RVHEAH", "RVHEAE", "RVHEAM", "RVHEAC", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH4", "LKHEAE4", "RVHEAM", "RVHEAC", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH3", "LKHEAE3", "RVHEAM", "LKHEAC9", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH2", "LKHEAE2", "RVHEAM", "LKHEAC9", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH2", "LKHEAE2", "RVHEAM", "LKHEACA", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH1", "LKHEAE1", "RVHEAM", "LKHEACA", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH1", "LKHEAE1", "RVHEAM", "LKHEACB", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH4", "LKHEAE4", "RVHEAM", "LKHEACB", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH2", "LKHEAE2", "RVHEAM", "RVHEAC", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["RVHEAH", "RVHEAE", "RVHEAM", "RVHEAC", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH3", "LKHEAE3", "RVHEAM", "LKHEAC9", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH1", "LKHEAE1", "RVHEAM", "LKHEAC9", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH1", "LKHEAE1", "RVHEAM", "LKHEACA", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH4", "LKHEAE4", "RVHEAM", "LKHEACA", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH4", "LKHEAE4", "RVHEAM", "LKHEACB", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
        ["LKHEAH1", "LKHEAE1", "RVHEAM", "LKHEACB", "RVHEAT", "RVHEAA", "RVHEAL", "RVHEAF"],
    ],
    [
        ["RVGNOH", "RVGNOE", "RVGNOM", "RVGNOC", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH3", "LKGNOE3", "LKGNOM4", "RVGNOC", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH2", "LKGNOE2", "RVGNOM", "LKGNOC3", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH2", "LKGNOE2", "LKGNOM9", "LKGNOC3", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH2", "LKGNOE2", "LKGNOM4", "LKGNOC3", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH3", "LKGNOE3", "RVGNOM", "LKGNOC5", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH3", "LKGNOE3", "LKGNOM9", "LKGNOC5", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH3", "LKGNOE3", "LKGNOM4", "LKGNOC5", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["RVGNOH", "RVGNOE", "RVGNOM", "RVGNOC", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH4", "LKGNOE4", "LKGNOM4", "RVGNOC", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH4", "LKGNOE4", "RVGNOM", "LKGNOC3", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH2", "LKGNOE2", "LKGNOM9", "LKGNOC3", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH4", "LKGNOE4", "LKGNOM4", "LKGNOC3", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH2", "LKGNOE2", "RVGNOM", "LKGNOC5", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH4", "LKGNOE4", "LKGNOM9", "LKGNOC5", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
        ["LKGNOH2", "LKGNOE2", "LKGNOM4", "LKGNOC5", "RVGNOT", "RVGNOA", "RVGNOL", "RVGNOF"],
    ],
    [
        ["RVELFH", "RVELFE", "RVELFM", "RVELFC", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH2", "LKELFE2", "RVELFM", "RVELFC", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH3", "LKELFE3", "RVELFM", "LKELFC3", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH1", "LKELFE1", "RVELFM", "LKELFC3", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH3", "LKELFE3", "RVELFM", "LKELFC4", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH4", "LKELFE4", "RVELFM", "LKELFC4", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH2", "LKELFE2", "RVELFM", "LKELFC5", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH3", "LKELFE3", "RVELFM", "LKELFC5", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["RVELFH", "RVELFE", "RVELFM", "RVELFC", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH2", "LKELFE2", "RVELFM", "RVELFC", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH3", "LKELFE3", "RVELFM", "LKELFC3", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH1", "LKELFE1", "RVELFM", "LKELFC3", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH3", "LKELFE3", "RVELFM", "LKELFC4", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH4", "LKELFE4", "RVELFM", "LKELFC4", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH2", "LKELFE2", "RVELFM", "LKELFC5", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
        ["LKELFH2", "LKELFE2", "RVELFM", "LKSOLCC", "RVELFT", "RVELFA", "RVELFL", "RVELFF"],
    ],
    [
        ["RVMYSH", "RVMYSE", "RVMYSM", "RVMYSC", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH1", "LKMYSE1", "LKMYSM6", "RVMYSC", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH3L", "LKMYSE3", "LKMYSM2", "RVMYSC", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH4L", "LKMYSE4", "LKMYSM1", "RVMYSC", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH1", "LKMYSE1", "RVMYSM", "LKMYSCD", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH2", "LKMYSE2", "LKMYSM6", "LKMYSCD", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH4L", "LKMYSE4", "LKMYSM2", "LKMYSCD", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH1L", "LKMYSE1", "LKMYSM1", "LKMYSCD", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH3", "LKMYSE3", "RVMYSM", "RVMYSC", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH1", "LKMYSE1", "LKMYSM6", "RVMYSC", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH2L", "LKMYSE2", "LKMYSM2", "RVMYSC", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH4L", "LKMYSE4", "LKMYSM1", "RVMYSC", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH4", "LKMYSE4", "RVMYSM", "LKMYSCD", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH2", "LKMYSE2", "LKMYSM6", "LKMYSCD", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH3L", "LKMYSE3", "LKMYSM2", "LKMYSCD", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
        ["LKMYSH1L", "LKMYSE1", "LKMYSM1", "LKMYSCD", "RVMYST", "RVMYSA", "RVMYSL", "RVMYSF"],
    ],
    [
        ["RVDWAH", "RVDWAE", "RVDWAM", "RVDWAC", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH2", "LKDWAE2", "RVDWAM", "RVDWAC", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH1", "LKDWAE1", "LKDWAM4", "LKDWAC1", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH1", "LKDWAE1", "RVDWAM", "LKDWAC1", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH4", "LKDWAE4", "LKDWAM4", "LKDWAC3", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH4", "LKDWAE4", "RVDWAM", "LKDWAC3", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH1", "LKDWAE1", "LKDWAM4", "LKDWAC5", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH1", "LKDWAE1", "RVDWAM", "LKDWAC5", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["RVDWAH", "RVDWAE", "LKDWAM4", "RVDWAC", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH2", "LKDWAE2", "RVDWAM", "RVDWAC", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH1", "LKDWAE1", "LKDWAM4", "LKDWAC1", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH1", "LKDWAE1", "RVDWAM", "LKDWAC1", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH4", "LKDWAE4", "LKDWAM4", "LKDWAC3", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH4", "LKDWAE4", "RVDWAM", "LKDWAC3", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH1", "LKDWAE1", "LKDWAM4", "LKDWAC5", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
        ["LKDWAH1", "LKDWAE1", "RVDWAM", "LKDWAC5", "RVDWAT", "RVDWAA", "RVDWAL", "RVDWAF"],
    ],
    [
        ["RVHUBH", "RVHUBE", "RVHUBM", "HBCAP0", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["RVHUBH", "RVHUBE", "RVHUBM", "HBCAP1", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["RVHUBH", "RVHUBE", "RVHUBM", "HBCAP2", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["RVHUBH", "RVHUBE", "RVHUBM", "HBCAP3", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["LKHUBH1", "LKHUBE1", "RVHUBM", "HBCAP4", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["LKHUBH1", "LKHUBE1", "RVHUBM", "HBCAP5", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["LKHUBH2", "LKHUBE2", "RVHUBM", "HBCAP6", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["LKHUBH2", "LKHUBE2", "RVHUBM", "HBCAP7", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["RVHUBH", "RVHUBE", "RVHUBM", "HBCAP0", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["RVHUBH", "RVHUBE", "RVHUBM", "HBCAP1", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["RVHUBH", "RVHUBE", "RVHUBM", "HBCAP2", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["RVHUBH", "RVHUBE", "RVHUBM", "HBCAP3", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["LKHUBH1", "LKHUBE1", "RVHUBM", "HBCAP4", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["LKHUBH1", "LKHUBE1", "RVHUBM", "HBCAP5", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["LKHUBH2", "LKHUBE2", "RVHUBM", "HBCAP6", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
        ["LKHUBH2", "LKHUBE2", "RVHUBM", "HBCAP7", "HBTOP", "RVHUBA", "RVHUBL", "HBBOOT"],
    ],
    [
        ["RVDRUH", "RVDRUE", "RVDRUM", "RVDRUC", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH1", "LKDRUE1", "RVDRUM", "RVDRUC", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH2", "LKDRUE2", "RVDRUM", "LKDRUC3", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH4", "LKDRUE4", "RVDRUM", "LKDRUC3", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH2", "LKDRUE2", "RVDRUM", "LKDRUC4", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH3", "LKDRUE3", "RVDRUM", "LKDRUC4", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH1", "LKDRUE1", "RVDRUM", "LKDRUC5", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH2", "LKDRUE2", "RVDRUM", "LKDRUC5", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["RVDRUH", "RVDRUE", "RVDRUM", "RVDRUC", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH1", "LKDRUE1", "RVDRUM", "RVDRUC", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH2", "LKDRUE2", "RVDRUM", "LKDRUC3", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH4", "LKDRUE4", "RVDRUM", "LKDRUC3", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH2", "LKDRUE2", "RVDRUM", "LKDRUC4", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH3", "LKDRUE3", "RVDRUM", "LKDRUC4", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH1", "LKDRUE1", "RVDRUM", "LKDRUC5", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
        ["LKDRUH1", "LKDRUE1", "RVDRUM", "LKDRUCC", "RVDRUT", "RVDRUA", "RVDRUL", "RVDRUF"],
    ],
];
const DEFAULT_TUNIC: [u8; 9] = [14, 12, 0, 11, 13, 11, 1, 13, 1];
const PART_SLOTS: [u32; 8] = [6, 8, 9, 7, 2, 3, 1, 5];
const SLOTS: [(u32, &str); 8] = [(1, "L"), (2, "T"), (3, "A"), (5, "F"), (6, "H"), (7, "C"), (8, "E"), (9, "M")];
fn model(r: &TestRoom, h: Character, slot: u32) -> Ptr {
    r.model_slot_get_ptr(h.model(slot).ptr())
}
fn color(r: &TestRoom, h: Character, slot: u32) -> u32 {
    r.mem.u32(h.model(slot).ptr() + 20)
}
fn is_r1(r: &TestRoom, h: Character, slot: u32) -> bool {
    model(r, h, slot) != NULL && color(r, h, slot) & 0xff00_0000 == 0x5200_0000
}
fn setup(r: &mut TestRoom, h: Character) {
    r.run_function(h, FAST_FUNCTION_MODELSETUP);
    r.character_bone_frame_all();
}
fn preset(r: &mut TestRoom, h: Character, class: u8) {
    assert_eq!(r.call_for(h, "RVPLAYER.DEFAULTLOOK", &[class as i32]), 1);
    setup(r, h);
}
fn naked(r: &mut TestRoom, h: Character) {
    for field in [h.helmet(), h.body_armor(), h.leg_armor()] {
        r.mem.set_item(field, 0);
    }
    setup(r, h);
}
fn assert_appearance(r: &TestRoom, h: Character, class: u8, variant: u8) {
    for (part, slot) in PART_SLOTS.into_iter().enumerate() {
        let original = EXPECTED[class as usize][variant as usize][part];
        if original.is_empty() {
            assert_eq!(model(r, h, slot), NULL, "class {class} variant {variant} absent hair");
            continue;
        }
        let name = if part == 4
            && [1, 4, 5, 7].contains(&class)
            && r.mem[h.equip_colors(1)] >> 4 != DEFAULT_TUNIC[class as usize]
        {
            if class==7 {"HBTOPB".to_string()}else{format!("LK{}B", &original[2..])}
        } else {
            original.to_owned()
        };
        assert_eq!(model(r, h, slot), r.file(&name, SDF_FILE_IS_RDY), "class {class} variant {variant} slot {slot}");
        assert!(is_r1(r, h, slot));
        let marker = color(r, h, slot);
        assert_eq!((marker >> 20) & 15, u32::from(class));
        assert_eq!((marker >> 16) & 15, u32::from(variant));
        assert_eq!((marker >> 12) & 7, part as u32);
        assert_eq!(marker & 255, u32::from(r.mem[h.equip_colors(1)]));
        let bank = if class==7&&part>=3{format!("HBSILK{}",((variant&3)+u8::from(variant>=8))&3)}else{format!("LK{}", &CLASSES[class as usize][2..])};
        assert_eq!(r.model_slot_texture(h.model(slot).ptr(), 3), r.file(&bank, SDF_FILE_IS_RGB));
    }
}
const HELMETS: [&str; 5] = ["RKHOOD", "RKCHAIN", "RKLIGHT", "RKHEAVY", "RKELDER"];
const HATS: [&str; 6] = ["MAGNET", "DOWSER", "MONOCLE", "SMITH", "GUARD", "CROWN"];
fn can_wear_helm(class: u8) -> bool {
    [0, 4, 6, 7, 8].contains(&class)
}
fn assert_face(r: &TestRoom, h: Character, class: u8, variant: u8) {
    for (part, slot) in [(0, 6), (1, 8), (2, 9)] {
        let label = EXPECTED[class as usize][variant as usize][part];
        assert_eq!(
            model(r, h, slot),
            r.file(label, SDF_FILE_IS_RDY),
            "face module {part}, class {class}, preset {variant}"
        );
        assert!(is_r1(r, h, slot));
        let k = color(r, h, slot);
        assert_eq!((k >> 20) & 15, u32::from(class));
        assert_eq!((k >> 16) & 15, u32::from(variant));
        assert_eq!(k & 255, u32::from(r.mem[h.equip_colors(1)]));
    }
}
fn assert_helmet(r: &TestRoom, h: Character, tier: usize) {
    assert_eq!(model(r, h, 7), r.file(HELMETS[tier], SDF_FILE_IS_RDY));
    assert!(!is_r1(r, h, 7));
    let atlas = r.file("RKSTEEL", SDF_FILE_IS_RGB);
    for i in 0..4 {
        assert_eq!(r.model_slot_texture(h.model(7).ptr(), i), atlas);
    }
}

fn assert_r1(r: &TestRoom, h: Character, class: u8) {
    assert_appearance(r, h, class, 0);
}
#[test]
fn character_r1_all_144_presets_and_colors() {
    let mut r = TestRoom::new();
    for class in 0..9 {
        let h = r.spawn_player([0., 0.], class);
        naked(&mut r, h);
        preset(&mut r, h, class);
        assert_r1(&r, h, class);
        let model_base = r.file(
            if [3, 6, 7].contains(&class) {
                "KPLRSM"
            } else if class == 1 {
                "WIZSTAFF"
            } else if class == 5 {
                "MYSRUNE"
            } else {
                "KPLRAN"
            },
            SDF_FILE_IS_RDY,
        );
        assert_eq!(model(&r, h, 0), model_base);
        for variant in 1..16u8 {
            r.mem[h.equip_colors(0)] = (variant << 4) | 3;
            r.mem[h.equip_colors(1)] = 0xa5;
            setup(&mut r, h);
            assert_appearance(&r, h, class, variant);
            assert_eq!(r.mem[h.equip_colors(0)], (variant << 4) | 3);
            assert_eq!(r.mem[h.equip_colors(1)], 0xa5);
        }
        preset(&mut r, h, class);
        assert_r1(&r, h, class);
        for i in 0..16u8 {
            r.mem[h.equip_colors(0)] = i;
            r.mem[h.equip_colors(1)] = (i << 4) | (15 - i);
            setup(&mut r, h);
            assert_r1(&r, h, class);
            assert_eq!(color(&r, h, 6) & 255, u32::from((i << 4) | (15 - i)));
            assert_eq!(r.mem[h.equip_colors(0)], i);
        }
        r.object.main_character_on[h.number() as usize] = 0;
    }
    let npc = r.spawn("CNKSMTH", [0., 0.], TEAM_NEUTRAL, 0);
    assert!(SLOTS.iter().all(|&(slot, _)| !is_r1(&r, npc, slot)), "NPCs must not silently use R1");
}
#[test]
fn character_r1_equipment_only_overrides_covered_modules() {
    let mut r = TestRoom::new();
    for class in 0..9 {
        let h = r.spawn_player([0., 0.], class);
        naked(&mut r, h);
        preset(&mut r, h, class);
        if can_wear_helm(class) {
            for variant in 0..16u8 {
                r.mem[h.equip_colors(0)] = (variant << 4) | 3;
                r.mem[h.equip_colors(1)] = 0xa5;
                for tier in 0..5usize {
                    for item_variant in 0..4u16 {
                        let id = 64 + tier as u16 * 4 + item_variant;
                        r.mem.set_item(h.helmet(), id);
                        setup(&mut r, h);
                        assert_face(&r, h, class, variant);
                        assert_helmet(&r, h, tier);
                        assert!(is_r1(&r, h, 2));
                        let eye = model(&r, h, 8);
                        let eye_key = color(&r, h, 8);
                        let closed = (0..32u16).find(|i| r.render.eye_frame_quad[*i as usize] == 3).unwrap();
                        let eye_name = EXPECTED[class as usize][variant as usize][1];
                        assert_eq!(
                            r.avatar_eye_model(eye, eye_key, closed),
                            Some(r.file(&format!("{eye_name}3"), SDF_FILE_IS_RDY))
                        );
                        assert_eq!(r.mem.item(h.helmet()), id);
                    }
                }
                r.mem.set_item(h.helmet(), 0);
                setup(&mut r, h);
                assert_appearance(&r, h, class, variant);
            }
        }
        preset(&mut r, h, class);
        r.mem.set_item(h.helmet(), 0);
        setup(&mut r, h);
        assert_r1(&r, h, class);
        for id in [84, 88, 92, 96, 100] {
            r.mem.set_item(h.body_armor(), id);
            setup(&mut r, h);
            for slot in [2, 3] {
                assert!(!is_r1(&r, h, slot), "body gear {id}, class {class}, slot {slot}");
            }
            assert!(is_r1(&r, h, 6));
        }
        r.mem.set_item(h.body_armor(), 0);
        setup(&mut r, h);
        assert_r1(&r, h, class);
        for id in [104, 108, 112, 116, 120] {
            r.mem.set_item(h.leg_armor(), id);
            setup(&mut r, h);
            for slot in [1, 5] {
                assert!(!is_r1(&r, h, slot), "leg gear {id}, class {class}, slot {slot}");
            }
            assert!(is_r1(&r, h, 6));
        }
        r.mem.set_item(h.leg_armor(), 0);
        setup(&mut r, h);
        assert_r1(&r, h, class);
        if class == 1 {
            for tier in 0..5 {
                r.equip(h, 1, 360 + tier);
                r.equip(h, 0, 365 + tier);
                assert_eq!(model(&r, h, 0), r.file("WIZSTAFF", SDF_FILE_IS_RDY));
                assert_eq!(model(&r, h, 12), r.file(&format!("ARCG{tier}"), SDF_FILE_IS_RDY));
                assert_eq!(model(&r, h, 11), r.file(&format!("ARCG{}", tier + 5), SDF_FILE_IS_RDY));
                assert_r1(&r, h, class);
            }
        }
        r.object.main_character_on[h.number() as usize] = 0;
    }
}
#[test]
fn character_r1_blink_uses_original_timer_and_three_poses() {
    let mut r = TestRoom::new();
    for class in 0..9 {
        let h = r.spawn_player([0., 0.], class);
        naked(&mut r, h);
        preset(&mut r, h, class);
        let eyes = model(&r, h, 8);
        let marker = color(&r, h, 8);
        r.mem[h.eye_action()] = 1;
        r.mem.set(h.eye_frame(), 0);
        let mut phases = std::collections::BTreeSet::new();
        for _ in 0..33 {
            let frame = r.mem.get(h.eye_frame());
            let phase = r.render.eye_frame_quad[(frame & 31) as usize];
            let expected = if phase == 0 {
                eyes
            } else {
                r.file(&format!("{}E{phase}", CLASSES[class as usize]), SDF_FILE_IS_RDY)
            };
            assert_eq!(r.avatar_eye_model(eyes, marker, frame), Some(expected));
            phases.insert(phase);
            r.run(1);
        }
        assert_eq!(phases.len(), 4);
        assert_eq!(r.mem.get(h.eye_frame()), 0);
        for variant in 1..16u8 {
            r.mem[h.equip_colors(0)] = (variant << 4) | 3;
            setup(&mut r, h);
            let eyes = model(&r, h, 8);
            let marker = color(&r, h, 8);
            let base = EXPECTED[class as usize][variant as usize][1];
            for frame in 0..32u16 {
                let phase = r.render.eye_frame_quad[frame as usize];
                let expected = if phase == 0 { eyes } else { r.file(&format!("{base}{phase}"), SDF_FILE_IS_RDY) };
                assert_eq!(r.avatar_eye_model(eyes, marker, frame), Some(expected));
            }
        }
        r.object.main_character_on[h.number() as usize] = 0;
    }
}

#[test]
fn character_r1_healer_quiver_uses_the_packaged_bun_without_changing_preset() {
    let mut r = TestRoom::new();
    let h = r.spawn_player([0., 0.], 2);
    naked(&mut r, h);
    r.mem[h.equip_colors(0)] = 0x23;
    setup(&mut r, h);
    assert_eq!(model(&r, h, 7), r.file("LKHEAC9", SDF_FILE_IS_RDY));
    r.equip(h, 1, 56);
    assert_eq!(model(&r, h, 7), r.file("RVHEAC", SDF_FILE_IS_RDY));
    assert_eq!(r.mem[h.equip_colors(0)], 0x23);
    r.equip(h, 1, 0);
    assert_eq!(model(&r, h, 7), r.file("LKHEAC9", SDF_FILE_IS_RDY));
}

#[test]
fn character_r1_druid_all_five_forms_and_return() {
    let mut r = TestRoom::new();
    let h = r.spawn_player([0., 0.], 8);
    naked(&mut r, h);
    preset(&mut r, h, 8);
    r.mem[h.equip_colors(0)] = 0xd3;
    r.mem.set_item(h.helmet(), 79);
    setup(&mut r, h);
    assert_face(&r, h, 8, 13);
    assert_helmet(&r, h, 3);
    r.mem[h.strength()] = 50;
    r.mem[h.hits_max()] = 50;
    r.mem[h.hits()] = 50;
    r.play(5);
    for (i, name) in ["KDF1", "KDF2", "KDF3", "KDF4", "KDF5"].into_iter().enumerate() {
        r.push(3);
        r.play(16);
        assert_eq!(r.wheel_get(h.number() as i32, 0), 5);
        r.wheel_set(h.number() as i32, 1, (i + 1) as i32);
        r.let_go(3);
        r.play(12);
        assert_eq!(r.mem[h.chosen()], (i + 1) as u8);
        assert_eq!(model(&r, h, 0), r.file(name, SDF_FILE_IS_RDY));
        assert!(SLOTS.iter().all(|&(slot, _)| !is_r1(&r, h, slot)));
        assert_eq!(r.mem[h.equip_colors(0)], 0xd3);
        assert_eq!(r.mem.item(h.helmet()), 79);
        assert_eq!(r.mem[h.mana()], 0);
        r.play(250);
    }
    r.push(3);
    r.play(2);
    r.let_go(3);
    r.play(20);
    assert_eq!(r.mem[h.chosen()], 0);
    assert_face(&r, h, 8, 13);
    assert_helmet(&r, h, 3);
    r.mem.set_item(h.helmet(), 0);
    setup(&mut r, h);
    assert_appearance(&r, h, 8, 13);
}
#[test]
fn character_r1_keeps_existing_regional_armor_bindings() {
    let mut r = TestRoom::new();
    let h = r.spawn_player([0., 0.], 0);
    naked(&mut r, h);
    preset(&mut r, h, 0);
    r.mem.set_item(h.helmet(), 1664);
    r.mem.set_item(h.body_armor(), 1668);
    r.mem.set_item(h.leg_armor(), 1672);
    setup(&mut r, h);
    for (slot, name) in [(6, "DVHELM"), (2, "DVBODY"), (3, "DVARMS"), (1, "DVLEGS"), (5, "DVFEET")] {
        assert_eq!(model(&r, h, slot), r.file(name, SDF_FILE_IS_RDY));
        assert!(!is_r1(&r, h, slot), "regional alloy must not be avatar-palette recolored");
    }
    assert_eq!(model(&r, h, 7), NULL);
    assert_eq!(r.model_slot_texture(h.model(6).ptr(), 1), r.file("DVALLOY", SDF_FILE_IS_RGB));
    naked(&mut r, h);
    assert_appearance(&r, h, 0, 0);
    let wizard = r.spawn_player([4., 0.], 1);
    naked(&mut r, wizard);
    preset(&mut r, wizard, 1);
    r.mem.set_item(wizard.body_armor(), 1800);
    setup(&mut r, wizard);
    assert_eq!(model(&r, wizard, 2), r.file("TWROBE", SDF_FILE_IS_RDY));
    assert!(!is_r1(&r, wizard, 2));
    assert_face(&r, wizard, 1, 0);
}

#[test]
fn character_r1_gnome_hats_and_vehicles_keep_new_face() {
    let mut r = TestRoom::new();
    let h = r.spawn_player([0., 0.], 3);
    naked(&mut r, h);
    preset(&mut r, h, 3);
    r.mem[h.intelligence()] = 60;
    r.mem[h.level()] = 12;
    for hat in 1..=6u8 {
        r.mem[h.hats_known()] |= 1 << hat;
        r.mem[h.hat_worn()] = 0;
        r.call_for(h, "INVENT.USEHAT", &[h.ptr() as i32, hat as i32]);
        setup(&mut r, h);
        assert_eq!(r.mem[h.hat_worn()], hat);
        assert_face(&r, h, 3, 0);
        assert_eq!(model(&r, h, 7), r.file(HATS[(hat - 1) as usize], SDF_FILE_IS_RDY));
        assert!(!is_r1(&r, h, 7));
    }
    r.mem[h.hat_worn()] = 0;
    setup(&mut r, h);
    assert_r1(&r, h, 3);
    r.mem[h.hat_worn()] = 5;
    setup(&mut r, h);
    for (script, subtype) in [("CKART", 0), ("CCOPTER", 0), ("CTANKE", 0), ("CTANKE", 128)] {
        let v = r.spawn(script, [0., 4.], TEAM_GOOD, subtype);
        r.mount(h, v);
        r.run(6);
        assert_eq!(r.mem.get(h.mount()), v.number());
        assert_face(&r, h, 3, 0);
        assert_eq!(model(&r, h, 7), r.file("GUARD", SDF_FILE_IS_RDY));
        r.dismount_from(v);
        r.run(2);
        r.object.main_character_on[v.number() as usize] = 0;
    }
}
#[test]
fn character_r1_party_1_2_4_and_input() {
    let mut r = TestRoom::new();
    let classes = [0, 3, 4, 1];
    let mut heroes = Vec::new();
    for count in [1, 2, 4] {
        while heroes.len() < count {
            let i = heroes.len();
            let h = r.spawn_player([i as f32 * 6., 0.], classes[i]);
            naked(&mut r, h);
            preset(&mut r, h, classes[i]);
            r.mem[h.equip_colors(0)] = ((i as u8 * 4 + 1) << 4) | 3;
            if can_wear_helm(classes[i]) {
                r.mem.set_item(h.helmet(), 81);
            }
            if classes[i] == 3 {
                r.mem[h.intelligence()] = 60;
                r.mem[h.level()] = 12;
                r.mem[h.hats_known()] |= 1 << 2;
                r.mem[h.hat_worn()] = 2;
            }
            setup(&mut r, h);
            heroes.push(h);
        }
        for (i, h) in heroes.iter().enumerate() {
            r.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
            r.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
        }
        let before = r.place(heroes[0]);
        r.point([0., 1.]);
        r.play(30);
        r.point([0.; 2]);
        r.play(5);
        let after = r.place(heroes[0]);
        assert!((after[0] - before[0]).hypot(after[1] - before[1]) > 0.5);
        for (i, h) in heroes.iter().enumerate() {
            let class = classes[i];
            let v = i as u8 * 4 + 1;
            assert_face(&r, *h, class, v);
            if can_wear_helm(class) {
                assert_helmet(&r, *h, 4);
            } else if class == 3 {
                assert_eq!(model(&r, *h, 7), r.file("DOWSER", SDF_FILE_IS_RDY));
            } else {
                assert_appearance(&r, *h, class, v);
            }
        }
    }
}
#[test]
#[ignore = "uses an isolated QA save profile"]
fn character_r1_legacy_and_new_appearance_save_reload() {
    let qa = std::env::var_os("HOME").unwrap();
    assert_eq!(std::path::Path::new(&qa), std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qa-home"));
    assert_eq!(Some(qa), std::env::var_os("USERPROFILE"));
    let mut r = TestRoom::new();
    r.call("MAPGEN.SETUP", &[]);
    let a = r.spawn_player([0., 0.], 0);
    naked(&mut r, a);
    let b = r.spawn_player([5., 0.], 4);
    naked(&mut r, b);
    for (i, h) in [a, b].into_iter().enumerate() {
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
        r.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
    }
    r.mem[a.equip_colors(0)] = 5;
    r.mem[a.equip_colors(1)] = 0x9a;
    r.mem[b.equip_colors(0)] = 0x89;
    r.mem[b.equip_colors(1)] = 0xc3;
    r.mem.set_item(a.helmet(), 81);
    r.mem.set_item(b.helmet(), 78);
    setup(&mut r, a);
    setup(&mut r, b);
    for _ in 0..2 {
        r.save_game(975);
        r.mem[a.equip_colors(0)] = 0xff;
        r.mem[b.equip_colors(1)] = 0;
        r.mem.set_item(a.helmet(), 0);
        r.mem.set_item(b.helmet(), 0);
        r.load_game(975);
        assert_eq!(
            [r.mem[a.equip_colors(0)], r.mem[a.equip_colors(1)], r.mem[b.equip_colors(0)], r.mem[b.equip_colors(1)]],
            [5, 0x9a, 0x89, 0xc3]
        );
        assert_eq!((r.mem.item(a.helmet()), r.mem.item(b.helmet())), (81, 78));
        assert_face(&r, a, 0, 0);
        assert_face(&r, b, 4, 8);
        assert_helmet(&r, a, 4);
        assert_helmet(&r, b, 3);
    }
}

#[test]
#[ignore = "native offscreen character art gallery"]
fn character_r1_native_gallery() {
    use crate::graphics::{camera::Camera, gl};
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/avatar-r1-gallery");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("inputs.txt");
    std::fs::write(&input, "seed 5\n99999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((960, 720), false));
    r.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    let capture = |r: &mut TestRoom, label: &str, angle: u16, distance: f32, point: [f32; 3]| {
        r.character_bone_frame_all();
        gl::skip(false);
        display_zbuffer_write_on();
        r.display_clear_buffers();
        r.display_look_from(&Camera {
            turn: [angle, 3900],
            turn_add: [0; 2],
            distance,
            wanted_distance: distance,
            target: point,
        });
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        r.draw_world();
        gl::show::<()>(|_, _| Ok(())).unwrap();
        crate::playtest::drawing::save_picture(out.join(format!("{label}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    for class in 0..9u8 {
        let h = r.spawn_player([0., 0.], class);
        preset(&mut r, h, class);
        r.mem.set(h.spin(), 16384);
        r.run(1);
        capture(&mut r, &format!("class-{class}-starting"), 6500, 12., [0., 0., 2.9]);
        naked(&mut r, h);
        r.run(1);
        for (i, a) in [0, 6500, 16384, 32768].into_iter().enumerate() {
            capture(&mut r, &format!("class-{class}-r1-{i}"), a, 12., [0., 0., 2.9]);
        }
        r.mem[h.equip_colors(0)] = 0x11;
        setup(&mut r, h);
        capture(&mut r, &format!("class-{class}-preset1"), 6500, 12., [0., 0., 2.9]);
        preset(&mut r, h, class);
        if [0, 1, 3, 4].contains(&class) {
            r.mem[h.equip_colors(0)] = 5;
            r.mem[h.equip_colors(1)] = 0x9c;
            setup(&mut r, h);
            r.run(1);
            capture(&mut r, &format!("class-{class}-colors"), 6500, 12., [0., 0., 2.9]);
            preset(&mut r, h, class);
            r.mem[h.eye_action()] = 1;
            r.mem.set(h.eye_frame(), 0);
            for i in 0..17 {
                if i % 2 == 0 {
                    capture(
                        &mut r,
                        &format!("class-{class}-blink-{i:02}"),
                        0,
                        6.5,
                        [0., 0., if [3, 6, 7].contains(&class) { 3.9 } else { 5.3 }],
                    );
                }
                r.run(1);
            }
        }
        r.object.main_character_on[h.number() as usize] = 0;
    }
}
#[test]
fn character_r1_original_creation_preview_uses_all_class_presets() {
    let mut r = TestRoom::new();
    let script = r.file("WSPAWN", SDF_FILE_IS_RUN);
    let window = Window::from_ptr(r.obj_spawn(WINDOW, 0.0, 0.0, 0.0, script, 65535)).unwrap();
    for class in 0..9u8 {
        for variant in [0u8, 7, 15] {
            let raw = (variant << 4) | 3;
            r.mem[window.equip_colors(0)] = raw;
            r.mem[window.equip_colors(1)] = 0x9a;
            r.call_as(window.ptr(), "WSPAWN.CLASSSETUP", &[i32::from(class), 0]);
            for (part, slot) in PART_SLOTS.into_iter().enumerate() {
                let label = EXPECTED[class as usize][variant as usize][part];
                let expected = if label.is_empty() {
                    NULL
                } else if part == 4 && [1, 4, 5, 7].contains(&class) && 9 != DEFAULT_TUNIC[class as usize] {
                    r.file(&format!("LK{}B", &label[2..]), SDF_FILE_IS_RDY)
                } else {
                    r.file(label, SDF_FILE_IS_RDY)
                };
                assert_eq!(
                    r.model_slot_get_ptr(window.model(slot).ptr()),
                    expected,
                    "class {class}, preset {variant}, module {part}"
                );
            }
            assert_eq!(r.mem[window.equip_colors(0)], raw);
            assert_eq!(r.mem[window.equip_colors(1)], 0x9a);
        }
    }
}

#[test]
#[ignore = "native headless appearance gallery: nine classes, three presets and expression closeups"]
fn character_r1_personalization_native_gallery() {
    use crate::graphics::{camera::Camera, gl};
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/appearance-native");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("input.txt");
    std::fs::write(&input, "seed 5\n99999 end\n").unwrap();
    playtest::start(input.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((960, 720), false));
    r.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    let capture = |r: &mut TestRoom, name: &str, angle: u16, distance: f32, point: [f32; 3]| {
        r.character_bone_frame_all();
        gl::skip(false);
        r.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[47, 48, 59]);
        display_zbuffer_write_on();
        r.display_clear_buffers();
        r.display_look_from(&Camera {
            turn: [angle, 3900],
            turn_add: [0; 2],
            distance,
            wanted_distance: distance,
            target: point,
        });
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        r.draw_world();
        gl::show::<()>(|_, _| Ok(())).unwrap();
        playtest::drawing::save_picture(out.join(format!("{name}.bmp")).to_str().unwrap()).unwrap();
    };
    for class in 0..9u8 {
        let h = r.spawn_player([0., 0.], class);
        naked(&mut r, h);
        preset(&mut r, h, class);
        r.mem.set(h.spin(), 16384);
        r.run(1);
        for v in [0u8, 7, 15] {
            if v == 0 {
                preset(&mut r, h, class);
            } else {
                r.mem[h.equip_colors(0)] = (v << 4) | 9;
                r.mem[h.equip_colors(1)] = 0xa5;
                setup(&mut r, h);
            }
            assert_appearance(&r, h, class, v);
            r.mem.set(h.spin(), 16384);
            r.character_bone_frame_all();
            let small = [3, 6, 7].contains(&class);
            let target = [0., 0., if small { 2.4 } else { 3.1 }];
            capture(&mut r, &format!("class-{class}-preset-{v:02}-front"), 6500, if small { 10. } else { 12. }, target);
            if v == 15 {
                capture(
                    &mut r,
                    &format!("class-{class}-preset-{v:02}-rear"),
                    32768,
                    if small { 10. } else { 12. },
                    target,
                );
                let head = [0., 0., if small { 3.9 } else { 5.3 }];
                r.mem.set(h.eye_frame(), 0);
                capture(&mut r, &format!("class-{class}-open"), 0, 6.5, head);
                let closed = (0..32u16).find(|&i| r.render.eye_frame_quad[i as usize] == 3).unwrap();
                r.mem.set(h.eye_frame(), closed);
                capture(&mut r, &format!("class-{class}-closed"), 0, 6.5, head);
            }
        }
        r.obj_destroy(h.ptr());
    }
}
#[test]
fn character_r1_inventory_equips_and_removes_helmets_without_new_class_permission() {
    for class in 0..9u8 {
        let mut r = TestRoom::new();
        let h = r.spawn_player([0., 0.], class);
        let window = r.open_status(h);
        naked(&mut r, h);
        r.mem[h.strength()] = 50;
        r.mem[h.equip_colors(0)] = 0x73;
        r.mem[h.equip_colors(1)] = 0xa5;
        for i in 0..16 {
            r.mem.set_item(h.item(i), 0);
        }
        r.mem.set_item(h.item(0), 81);
        setup(&mut r, h);
        assert_appearance(&r, h, class, 7);
        let _ = r.call_as(window.ptr(), "WBAG.QUICK", &[224, 1]);
        if can_wear_helm(class) {
            assert_eq!(r.mem.item(h.helmet()), 81);
            assert_eq!(r.mem.item(h.item(0)), 0);
            assert_face(&r, h, class, 7);
            assert_helmet(&r, h, 4);
            let _ = r.call_as(window.ptr(), "WBAG.QUICK", &[246, 1]);
            assert_eq!(r.mem.item(h.helmet()), 0);
            assert_eq!(r.mem.item(h.item(0)), 81);
            assert_appearance(&r, h, class, 7);
        } else {
            assert_eq!(r.mem.item(h.helmet()), 0, "helmet must remain forbidden for class {class}");
            assert_eq!(r.mem.item(h.item(0)), 81);
            assert_appearance(&r, h, class, 7);
        }
        assert_eq!(r.mem[h.equip_colors(0)], 0x73);
        assert_eq!(r.mem[h.equip_colors(1)], 0xa5);
    }
}

#[test]
#[ignore = "native headless helmet/hat gallery with same face and preset before/after"]
fn character_r1_headgear_native_gallery() {
    use crate::graphics::{camera::Camera, gl};
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/appearance-headgear-native");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("input.txt");
    std::fs::write(&input, "seed 5\n99999 end\n").unwrap();
    playtest::start(input.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((960, 720), false));
    r.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    let capture = |r: &mut TestRoom, label: &str, class: u8, turn: u16| {
        let small = [3, 6, 7].contains(&class);
        for _ in 0..2 {
            r.character_bone_frame_all();
            gl::skip(false);
            r.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[47, 48, 59]);
            display_zbuffer_write_on();
            r.display_clear_buffers();
            r.display_look_from(&Camera {
                turn: [turn, 3900],
                turn_add: [0; 2],
                distance: 9.,
                wanted_distance: 9.,
                target: [0., 0., if small { 3.9 } else { 5.3 }],
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            r.draw_world();
            gl::show::<()>(|_, _| Ok(())).unwrap();
        }
        playtest::drawing::save_picture(out.join(format!("{label}.bmp")).to_str().unwrap()).unwrap();
    };
    for class in [0u8, 4, 6, 7, 8, 3] {
        let h = r.spawn_player([0., 0.], class);
        naked(&mut r, h);
        let v = if class == 3 { 11u8 } else { 3u8 };
        r.mem[h.equip_colors(0)] = (v << 4) | 3;
        r.mem[h.equip_colors(1)] = 0xa5;
        r.mem.set(h.spin(), 16384);
        r.run(1);
        setup(&mut r, h);
        assert_appearance(&r, h, class, v);
        capture(&mut r, &format!("class-{class}-bare"), class, 6500);
        if class == 3 {
            r.mem[h.intelligence()] = 60;
            r.mem[h.level()] = 12;
            for hat in 1..=6u8 {
                r.mem[h.hats_known()] |= 1 << hat;
                r.mem[h.hat_worn()] = hat;
                setup(&mut r, h);
                assert_face(&r, h, class, v);
                assert_eq!(model(&r, h, 7), r.file(HATS[(hat - 1) as usize], SDF_FILE_IS_RDY));
                capture(&mut r, &format!("class-{class}-hat-{hat}"), class, 6500);
            }
        } else {
            for tier in 0..5usize {
                r.mem.set_item(h.helmet(), 64 + tier as u16 * 4);
                setup(&mut r, h);
                assert_face(&r, h, class, v);
                assert_helmet(&r, h, tier);
                capture(&mut r, &format!("class-{class}-helmet-{tier}"), class, 6500);
            }
            capture(&mut r, &format!("class-{class}-helmet-profile"), class, 16384);
            let closed = (0..32u16).find(|i| r.render.eye_frame_quad[*i as usize] == 3).unwrap();
            r.mem.set(h.eye_frame(), closed);
            capture(&mut r, &format!("class-{class}-helmet-blink-closed"), class, 6500);
        }
        r.mem.set_item(h.helmet(), 0);
        if class == 3 {
            r.mem[h.hat_worn()] = 0;
        }
        r.mem.set(h.eye_frame(), 0);
        setup(&mut r, h);
        assert_appearance(&r, h, class, v);
        capture(&mut r, &format!("class-{class}-removed"), class, 6500);
        r.obj_destroy(h.ptr());
    }
}

#[test]
fn forest_canopy_helm_preserves_approved_faces_and_unequips_cleanly() {
    let mut r = TestRoom::new();
    for class in [0, 4, 6, 7, 8] {
        let h = r.spawn_player([0., 0.], class);
        naked(&mut r, h);
        preset(&mut r, h, class);
        for variant in 0..16u8 {
            r.mem[h.equip_colors(0)] = (variant << 4) | 3;
            r.mem[h.equip_colors(1)] = 0xa5;
            setup(&mut r, h);
            let before = [6, 7, 8, 9].map(|slot| model(&r, h, slot));
            r.mem.set_item(h.helmet(), 1536);
            setup(&mut r, h);
            assert_face(&r, h, class, variant);
            assert_eq!(model(&r, h, 7), r.file("FHCOVER", SDF_FILE_IS_RDY));
            assert_ne!(model(&r, h, 7), r.file("RKCHAIN", SDF_FILE_IS_RDY));
            assert_ne!(model(&r, h, 6), r.file("FHHELM", SDF_FILE_IS_RDY));
            assert!(!is_r1(&r, h, 7));
            r.mem.set_item(h.helmet(), 0);
            setup(&mut r, h);
            assert_eq!([6, 7, 8, 9].map(|slot| model(&r, h, slot)), before);
            assert_face(&r, h, class, variant);
        }
        r.object.main_character_on[h.number() as usize] = 0;
    }
}

#[test]
fn player_combat_r1_native_aliases_preserve_npc_frames_joints_and_action_flags() {
    let mut r=TestRoom::new();
    for (old,new) in [("PLAYER","KPLRAN"),("PLAYERSM","KPLRSM")] {
        let a=r.file(old,SDF_FILE_IS_RDY);
        let b=r.file(new,SDF_FILE_IS_RDY);
        assert_ne!(a,b);
        assert_eq!(r.mem.u16(a+4),690);
        assert_eq!(r.mem.slice(a,266),r.mem.slice(b,266));
        let mut modified=0;
        for frame in 0..690u16 {
            let pa=r.get_start_of_frame(a,frame);
            let pb=r.get_start_of_frame(b,frame);
            assert_ne!(pa,NULL);assert_ne!(pb,NULL);
            // action, event flags, base model, native XY displacement
            assert_eq!(r.mem.slice(pa,11),r.mem.slice(pb,11));
            // 69 decoded bone normal/side vectors; all 59 joint positions
            // and every attachment bone outside the enumerated artist set.
            for bone in 0..69u32 {
                let start=11+bone*24;
                if ![0,1,9,11,14,15,16,18].contains(&bone) {
                    assert_eq!(r.mem.slice(pa+start,24),r.mem.slice(pb+start,24));
                }
            }
            assert_eq!(r.mem.slice(pa+11+69*24,59*12),r.mem.slice(pb+11+69*24,59*12));
            modified+=usize::from(r.mem.slice(pa+11,69*24)!=r.mem.slice(pb+11,69*24));
        }
        assert!(modified>=500,"{new}: actual native orientations changed");
    }
    // The approved R2 Enchanter (subtype 0) has an independent native
    // art bank already; other Warlock subtypes keep the classic PLAYER.
    let enchanter=r.spawn("CWARLOCK",[0.,0.],TEAM_MONSTER,0);
    let warlock=r.spawn("CWARLOCK",[12.,0.],TEAM_MONSTER,64);
    let squire=r.spawn("CSQUIRE",[24.,0.],TEAM_MONSTER,0);
    assert_eq!(model(&r,enchanter,0),r.file("KREPLAY",SDF_FILE_IS_RDY));
    assert_eq!(model(&r,warlock,0),r.file("PLAYER",SDF_FILE_IS_RDY));
    assert_eq!(model(&r,squire,0),r.file("PLAYERSM",SDF_FILE_IS_RDY));
}
