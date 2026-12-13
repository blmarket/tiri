//! Authoritative key-code scalar domains.

use super::mouse::mouse_event;
use crate::shared::client::{ClientRef, ClientWeak};
use std::time::{SystemTime, UNIX_EPOCH};

pub type key_code = ::core::ffi::c_ulonglong;

pub(crate) type key_code_type = ::core::ffi::c_uint;
pub(crate) const KEYC_TYPE_NOTYPE: key_code_type = 15;
pub const KEYC_TYPE_WHEELRIGHT: key_code_type = 14;
pub(crate) const KEYC_TYPE_WHEELLEFT: key_code_type = 13;
pub const KEYC_TYPE_TRIPLECLICK: key_code_type = 12;
pub(crate) const KEYC_TYPE_DOUBLECLICK: key_code_type = 11;
pub(crate) const KEYC_TYPE_SECONDCLICK: key_code_type = 10;
pub(crate) const KEYC_TYPE_WHEELUP: key_code_type = 9;
pub(crate) const KEYC_TYPE_WHEELDOWN: key_code_type = 8;
pub(crate) const KEYC_TYPE_MOUSEDRAGEND: key_code_type = 7;
pub(crate) const KEYC_TYPE_MOUSEDRAG: key_code_type = 6;
pub(crate) const KEYC_TYPE_MOUSEUP: key_code_type = 5;
pub(crate) const KEYC_TYPE_MOUSEDOWN: key_code_type = 4;
pub const KEYC_TYPE_MOUSEMOVE: key_code_type = 3;
pub(crate) const KEYC_TYPE_FUNCTION: key_code_type = 2;
pub(crate) const KEYC_TYPE_USER: key_code_type = 1;
pub(crate) const KEYC_TYPE_UNICODE: key_code_type = 0;
pub(crate) type key_code_mouse_location = ::core::ffi::c_uint;

pub(crate) const KEYC_ANY: key_code = 8589934596;
pub(crate) const KEYC_BSPACE: key_code = 8589934599;
pub(crate) const KEYC_BTAB: key_code = 8589934618;
pub(crate) const KEYC_CLICK_TIMEOUT: ::core::ffi::c_int = 300;
pub const KEYC_CTRL: key_code = 35184372088832;
pub const KEYC_CURSOR: key_code = 1125899906842624;
pub(crate) const KEYC_DC: key_code = 8589934613;
pub(crate) const KEYC_DOUBLECLICK: key_code = 8589934643;
pub(crate) const KEYC_DOUBLECLICK10_BORDER: key_code = 47244642821;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL0: key_code = 47244642826;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL1: key_code = 47244642827;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL2: key_code = 47244642828;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL3: key_code = 47244642829;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL4: key_code = 47244642830;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL5: key_code = 47244642831;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL6: key_code = 47244642832;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL7: key_code = 47244642833;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL8: key_code = 47244642834;
pub(crate) const KEYC_DOUBLECLICK10_CONTROL9: key_code = 47244642835;
pub(crate) const KEYC_DOUBLECLICK10_EMPTY: key_code = 47244642825;
pub(crate) const KEYC_DOUBLECLICK10_PANE: key_code = 47244642816;
pub(crate) const KEYC_DOUBLECLICK10_SCROLLBAR_DOWN: key_code = 47244642824;
pub(crate) const KEYC_DOUBLECLICK10_SCROLLBAR_SLIDER: key_code = 47244642823;
pub(crate) const KEYC_DOUBLECLICK10_SCROLLBAR_UP: key_code = 47244642822;
pub(crate) const KEYC_DOUBLECLICK10_STATUS: key_code = 47244642817;
pub(crate) const KEYC_DOUBLECLICK10_STATUS_DEFAULT: key_code = 47244642820;
pub(crate) const KEYC_DOUBLECLICK10_STATUS_LEFT: key_code = 47244642818;
pub(crate) const KEYC_DOUBLECLICK10_STATUS_RIGHT: key_code = 47244642819;
pub(crate) const KEYC_DOUBLECLICK11_BORDER: key_code = 47244643077;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL0: key_code = 47244643082;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL1: key_code = 47244643083;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL2: key_code = 47244643084;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL3: key_code = 47244643085;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL4: key_code = 47244643086;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL5: key_code = 47244643087;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL6: key_code = 47244643088;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL7: key_code = 47244643089;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL8: key_code = 47244643090;
pub(crate) const KEYC_DOUBLECLICK11_CONTROL9: key_code = 47244643091;
pub(crate) const KEYC_DOUBLECLICK11_EMPTY: key_code = 47244643081;
pub(crate) const KEYC_DOUBLECLICK11_PANE: key_code = 47244643072;
pub(crate) const KEYC_DOUBLECLICK11_SCROLLBAR_DOWN: key_code = 47244643080;
pub(crate) const KEYC_DOUBLECLICK11_SCROLLBAR_SLIDER: key_code = 47244643079;
pub(crate) const KEYC_DOUBLECLICK11_SCROLLBAR_UP: key_code = 47244643078;
pub(crate) const KEYC_DOUBLECLICK11_STATUS: key_code = 47244643073;
pub(crate) const KEYC_DOUBLECLICK11_STATUS_DEFAULT: key_code = 47244643076;
pub(crate) const KEYC_DOUBLECLICK11_STATUS_LEFT: key_code = 47244643074;
pub(crate) const KEYC_DOUBLECLICK11_STATUS_RIGHT: key_code = 47244643075;
pub(crate) const KEYC_DOUBLECLICK1_BORDER: key_code = 47244640517;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL0: key_code = 47244640522;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL1: key_code = 47244640523;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL2: key_code = 47244640524;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL3: key_code = 47244640525;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL4: key_code = 47244640526;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL5: key_code = 47244640527;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL6: key_code = 47244640528;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL7: key_code = 47244640529;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL8: key_code = 47244640530;
pub(crate) const KEYC_DOUBLECLICK1_CONTROL9: key_code = 47244640531;
pub(crate) const KEYC_DOUBLECLICK1_EMPTY: key_code = 47244640521;
pub(crate) const KEYC_DOUBLECLICK1_PANE: key_code = 47244640512;
pub(crate) const KEYC_DOUBLECLICK1_SCROLLBAR_DOWN: key_code = 47244640520;
pub(crate) const KEYC_DOUBLECLICK1_SCROLLBAR_SLIDER: key_code = 47244640519;
pub(crate) const KEYC_DOUBLECLICK1_SCROLLBAR_UP: key_code = 47244640518;
pub(crate) const KEYC_DOUBLECLICK1_STATUS: key_code = 47244640513;
pub(crate) const KEYC_DOUBLECLICK1_STATUS_DEFAULT: key_code = 47244640516;
pub(crate) const KEYC_DOUBLECLICK1_STATUS_LEFT: key_code = 47244640514;
pub(crate) const KEYC_DOUBLECLICK1_STATUS_RIGHT: key_code = 47244640515;
pub(crate) const KEYC_DOUBLECLICK2_BORDER: key_code = 47244640773;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL0: key_code = 47244640778;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL1: key_code = 47244640779;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL2: key_code = 47244640780;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL3: key_code = 47244640781;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL4: key_code = 47244640782;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL5: key_code = 47244640783;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL6: key_code = 47244640784;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL7: key_code = 47244640785;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL8: key_code = 47244640786;
pub(crate) const KEYC_DOUBLECLICK2_CONTROL9: key_code = 47244640787;
pub(crate) const KEYC_DOUBLECLICK2_EMPTY: key_code = 47244640777;
pub(crate) const KEYC_DOUBLECLICK2_PANE: key_code = 47244640768;
pub(crate) const KEYC_DOUBLECLICK2_SCROLLBAR_DOWN: key_code = 47244640776;
pub(crate) const KEYC_DOUBLECLICK2_SCROLLBAR_SLIDER: key_code = 47244640775;
pub(crate) const KEYC_DOUBLECLICK2_SCROLLBAR_UP: key_code = 47244640774;
pub(crate) const KEYC_DOUBLECLICK2_STATUS: key_code = 47244640769;
pub(crate) const KEYC_DOUBLECLICK2_STATUS_DEFAULT: key_code = 47244640772;
pub(crate) const KEYC_DOUBLECLICK2_STATUS_LEFT: key_code = 47244640770;
pub(crate) const KEYC_DOUBLECLICK2_STATUS_RIGHT: key_code = 47244640771;
pub(crate) const KEYC_DOUBLECLICK3_BORDER: key_code = 47244641029;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL0: key_code = 47244641034;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL1: key_code = 47244641035;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL2: key_code = 47244641036;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL3: key_code = 47244641037;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL4: key_code = 47244641038;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL5: key_code = 47244641039;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL6: key_code = 47244641040;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL7: key_code = 47244641041;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL8: key_code = 47244641042;
pub(crate) const KEYC_DOUBLECLICK3_CONTROL9: key_code = 47244641043;
pub(crate) const KEYC_DOUBLECLICK3_EMPTY: key_code = 47244641033;
pub(crate) const KEYC_DOUBLECLICK3_PANE: key_code = 47244641024;
pub(crate) const KEYC_DOUBLECLICK3_SCROLLBAR_DOWN: key_code = 47244641032;
pub(crate) const KEYC_DOUBLECLICK3_SCROLLBAR_SLIDER: key_code = 47244641031;
pub(crate) const KEYC_DOUBLECLICK3_SCROLLBAR_UP: key_code = 47244641030;
pub(crate) const KEYC_DOUBLECLICK3_STATUS: key_code = 47244641025;
pub(crate) const KEYC_DOUBLECLICK3_STATUS_DEFAULT: key_code = 47244641028;
pub(crate) const KEYC_DOUBLECLICK3_STATUS_LEFT: key_code = 47244641026;
pub(crate) const KEYC_DOUBLECLICK3_STATUS_RIGHT: key_code = 47244641027;
pub(crate) const KEYC_DOUBLECLICK6_BORDER: key_code = 47244641797;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL0: key_code = 47244641802;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL1: key_code = 47244641803;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL2: key_code = 47244641804;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL3: key_code = 47244641805;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL4: key_code = 47244641806;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL5: key_code = 47244641807;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL6: key_code = 47244641808;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL7: key_code = 47244641809;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL8: key_code = 47244641810;
pub(crate) const KEYC_DOUBLECLICK6_CONTROL9: key_code = 47244641811;
pub(crate) const KEYC_DOUBLECLICK6_EMPTY: key_code = 47244641801;
pub(crate) const KEYC_DOUBLECLICK6_PANE: key_code = 47244641792;
pub(crate) const KEYC_DOUBLECLICK6_SCROLLBAR_DOWN: key_code = 47244641800;
pub(crate) const KEYC_DOUBLECLICK6_SCROLLBAR_SLIDER: key_code = 47244641799;
pub(crate) const KEYC_DOUBLECLICK6_SCROLLBAR_UP: key_code = 47244641798;
pub(crate) const KEYC_DOUBLECLICK6_STATUS: key_code = 47244641793;
pub(crate) const KEYC_DOUBLECLICK6_STATUS_DEFAULT: key_code = 47244641796;
pub(crate) const KEYC_DOUBLECLICK6_STATUS_LEFT: key_code = 47244641794;
pub(crate) const KEYC_DOUBLECLICK6_STATUS_RIGHT: key_code = 47244641795;
pub(crate) const KEYC_DOUBLECLICK7_BORDER: key_code = 47244642053;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL0: key_code = 47244642058;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL1: key_code = 47244642059;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL2: key_code = 47244642060;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL3: key_code = 47244642061;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL4: key_code = 47244642062;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL5: key_code = 47244642063;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL6: key_code = 47244642064;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL7: key_code = 47244642065;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL8: key_code = 47244642066;
pub(crate) const KEYC_DOUBLECLICK7_CONTROL9: key_code = 47244642067;
pub(crate) const KEYC_DOUBLECLICK7_EMPTY: key_code = 47244642057;
pub(crate) const KEYC_DOUBLECLICK7_PANE: key_code = 47244642048;
pub(crate) const KEYC_DOUBLECLICK7_SCROLLBAR_DOWN: key_code = 47244642056;
pub(crate) const KEYC_DOUBLECLICK7_SCROLLBAR_SLIDER: key_code = 47244642055;
pub(crate) const KEYC_DOUBLECLICK7_SCROLLBAR_UP: key_code = 47244642054;
pub(crate) const KEYC_DOUBLECLICK7_STATUS: key_code = 47244642049;
pub(crate) const KEYC_DOUBLECLICK7_STATUS_DEFAULT: key_code = 47244642052;
pub(crate) const KEYC_DOUBLECLICK7_STATUS_LEFT: key_code = 47244642050;
pub(crate) const KEYC_DOUBLECLICK7_STATUS_RIGHT: key_code = 47244642051;
pub(crate) const KEYC_DOUBLECLICK8_BORDER: key_code = 47244642309;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL0: key_code = 47244642314;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL1: key_code = 47244642315;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL2: key_code = 47244642316;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL3: key_code = 47244642317;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL4: key_code = 47244642318;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL5: key_code = 47244642319;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL6: key_code = 47244642320;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL7: key_code = 47244642321;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL8: key_code = 47244642322;
pub(crate) const KEYC_DOUBLECLICK8_CONTROL9: key_code = 47244642323;
pub(crate) const KEYC_DOUBLECLICK8_EMPTY: key_code = 47244642313;
pub(crate) const KEYC_DOUBLECLICK8_PANE: key_code = 47244642304;
pub(crate) const KEYC_DOUBLECLICK8_SCROLLBAR_DOWN: key_code = 47244642312;
pub(crate) const KEYC_DOUBLECLICK8_SCROLLBAR_SLIDER: key_code = 47244642311;
pub(crate) const KEYC_DOUBLECLICK8_SCROLLBAR_UP: key_code = 47244642310;
pub(crate) const KEYC_DOUBLECLICK8_STATUS: key_code = 47244642305;
pub(crate) const KEYC_DOUBLECLICK8_STATUS_DEFAULT: key_code = 47244642308;
pub(crate) const KEYC_DOUBLECLICK8_STATUS_LEFT: key_code = 47244642306;
pub(crate) const KEYC_DOUBLECLICK8_STATUS_RIGHT: key_code = 47244642307;
pub(crate) const KEYC_DOUBLECLICK9_BORDER: key_code = 47244642565;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL0: key_code = 47244642570;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL1: key_code = 47244642571;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL2: key_code = 47244642572;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL3: key_code = 47244642573;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL4: key_code = 47244642574;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL5: key_code = 47244642575;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL6: key_code = 47244642576;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL7: key_code = 47244642577;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL8: key_code = 47244642578;
pub(crate) const KEYC_DOUBLECLICK9_CONTROL9: key_code = 47244642579;
pub(crate) const KEYC_DOUBLECLICK9_EMPTY: key_code = 47244642569;
pub(crate) const KEYC_DOUBLECLICK9_PANE: key_code = 47244642560;
pub(crate) const KEYC_DOUBLECLICK9_SCROLLBAR_DOWN: key_code = 47244642568;
pub(crate) const KEYC_DOUBLECLICK9_SCROLLBAR_SLIDER: key_code = 47244642567;
pub(crate) const KEYC_DOUBLECLICK9_SCROLLBAR_UP: key_code = 47244642566;
pub(crate) const KEYC_DOUBLECLICK9_STATUS: key_code = 47244642561;
pub(crate) const KEYC_DOUBLECLICK9_STATUS_DEFAULT: key_code = 47244642564;
pub(crate) const KEYC_DOUBLECLICK9_STATUS_LEFT: key_code = 47244642562;
pub(crate) const KEYC_DOUBLECLICK9_STATUS_RIGHT: key_code = 47244642563;
pub(crate) const KEYC_DOWN: key_code = 8589934620;
pub(crate) const KEYC_DRAGGING: key_code = 8589934642;
pub(crate) const KEYC_END: key_code = 8589934615;
pub(crate) const KEYC_F1: key_code = 8589934600;
pub(crate) const KEYC_F10: key_code = 8589934609;
pub(crate) const KEYC_F11: key_code = 8589934610;
pub(crate) const KEYC_F12: key_code = 8589934611;
pub(crate) const KEYC_F2: key_code = 8589934601;
pub(crate) const KEYC_F3: key_code = 8589934602;
pub(crate) const KEYC_F4: key_code = 8589934603;
pub(crate) const KEYC_F5: key_code = 8589934604;
pub(crate) const KEYC_F6: key_code = 8589934605;
pub(crate) const KEYC_F7: key_code = 8589934606;
pub(crate) const KEYC_F8: key_code = 8589934607;
pub(crate) const KEYC_F9: key_code = 8589934608;
pub(crate) const KEYC_FOCUS_IN: key_code = 8589934594;
pub(crate) const KEYC_FOCUS_OUT: key_code = 8589934595;
pub(crate) const KEYC_HOME: key_code = 8589934614;
pub(crate) const KEYC_IC: key_code = 8589934612;
pub(crate) const KEYC_IMPLIED_META: key_code = 2251799813685248;
pub(crate) const KEYC_BUILD_MODIFIERS: key_code = 4503599627370496;
pub const KEYC_MASK_MODIFIERS: key_code = 280375465082880;
pub(crate) const KEYC_KEYPAD: key_code = 562949953421312;
pub(crate) const KEYC_KP_EIGHT: key_code = 8589934627;
pub(crate) const KEYC_KP_ENTER: key_code = 8589934636;
pub(crate) const KEYC_KP_FIVE: key_code = 8589934631;
pub(crate) const KEYC_KP_FOUR: key_code = 8589934630;
pub(crate) const KEYC_KP_MINUS: key_code = 8589934625;
pub(crate) const KEYC_KP_NINE: key_code = 8589934628;
pub(crate) const KEYC_KP_ONE: key_code = 8589934633;
pub(crate) const KEYC_KP_PERIOD: key_code = 8589934638;
pub(crate) const KEYC_KP_PLUS: key_code = 8589934629;
pub(crate) const KEYC_KP_SEVEN: key_code = 8589934626;
pub(crate) const KEYC_KP_SIX: key_code = 8589934632;
pub(crate) const KEYC_KP_SLASH: key_code = 8589934623;
pub(crate) const KEYC_KP_STAR: key_code = 8589934624;
pub(crate) const KEYC_KP_THREE: key_code = 8589934635;
pub(crate) const KEYC_KP_TWO: key_code = 8589934634;
pub(crate) const KEYC_KP_ZERO: key_code = 8589934637;
pub(crate) const KEYC_LEFT: key_code = 8589934621;
pub const KEYC_LITERAL: key_code = 281474976710656;
pub const KEYC_MASK_FLAGS: key_code = 71776119061217280;
pub const KEYC_MASK_KEY: key_code = 1099511627775;
pub const KEYC_MASK_TYPE: key_code = 1095216660480;
pub(crate) const KEYC_META: key_code = 17592186044416;
pub const KEYC_MOUSE: key_code = 8589934641;
pub(crate) const KEYC_MOUSEDOWN10_BORDER: key_code = 17179871749;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL0: key_code = 17179871754;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL1: key_code = 17179871755;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL2: key_code = 17179871756;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL3: key_code = 17179871757;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL4: key_code = 17179871758;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL5: key_code = 17179871759;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL6: key_code = 17179871760;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL7: key_code = 17179871761;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL8: key_code = 17179871762;
pub(crate) const KEYC_MOUSEDOWN10_CONTROL9: key_code = 17179871763;
pub(crate) const KEYC_MOUSEDOWN10_EMPTY: key_code = 17179871753;
pub(crate) const KEYC_MOUSEDOWN10_PANE: key_code = 17179871744;
pub(crate) const KEYC_MOUSEDOWN10_SCROLLBAR_DOWN: key_code = 17179871752;
pub(crate) const KEYC_MOUSEDOWN10_SCROLLBAR_SLIDER: key_code = 17179871751;
pub(crate) const KEYC_MOUSEDOWN10_SCROLLBAR_UP: key_code = 17179871750;
pub(crate) const KEYC_MOUSEDOWN10_STATUS: key_code = 17179871745;
pub(crate) const KEYC_MOUSEDOWN10_STATUS_DEFAULT: key_code = 17179871748;
pub(crate) const KEYC_MOUSEDOWN10_STATUS_LEFT: key_code = 17179871746;
pub(crate) const KEYC_MOUSEDOWN10_STATUS_RIGHT: key_code = 17179871747;
pub(crate) const KEYC_MOUSEDOWN11_BORDER: key_code = 17179872005;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL0: key_code = 17179872010;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL1: key_code = 17179872011;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL2: key_code = 17179872012;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL3: key_code = 17179872013;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL4: key_code = 17179872014;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL5: key_code = 17179872015;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL6: key_code = 17179872016;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL7: key_code = 17179872017;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL8: key_code = 17179872018;
pub(crate) const KEYC_MOUSEDOWN11_CONTROL9: key_code = 17179872019;
pub(crate) const KEYC_MOUSEDOWN11_EMPTY: key_code = 17179872009;
pub(crate) const KEYC_MOUSEDOWN11_PANE: key_code = 17179872000;
pub(crate) const KEYC_MOUSEDOWN11_SCROLLBAR_DOWN: key_code = 17179872008;
pub(crate) const KEYC_MOUSEDOWN11_SCROLLBAR_SLIDER: key_code = 17179872007;
pub(crate) const KEYC_MOUSEDOWN11_SCROLLBAR_UP: key_code = 17179872006;
pub(crate) const KEYC_MOUSEDOWN11_STATUS: key_code = 17179872001;
pub(crate) const KEYC_MOUSEDOWN11_STATUS_DEFAULT: key_code = 17179872004;
pub(crate) const KEYC_MOUSEDOWN11_STATUS_LEFT: key_code = 17179872002;
pub(crate) const KEYC_MOUSEDOWN11_STATUS_RIGHT: key_code = 17179872003;
pub(crate) const KEYC_MOUSEDOWN1_BORDER: key_code = 17179869445;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL0: key_code = 17179869450;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL1: key_code = 17179869451;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL2: key_code = 17179869452;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL3: key_code = 17179869453;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL4: key_code = 17179869454;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL5: key_code = 17179869455;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL6: key_code = 17179869456;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL7: key_code = 17179869457;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL8: key_code = 17179869458;
pub(crate) const KEYC_MOUSEDOWN1_CONTROL9: key_code = 17179869459;
pub(crate) const KEYC_MOUSEDOWN1_EMPTY: key_code = 17179869449;
pub(crate) const KEYC_MOUSEDOWN1_PANE: key_code = 17179869440;
pub(crate) const KEYC_MOUSEDOWN1_SCROLLBAR_DOWN: key_code = 17179869448;
pub(crate) const KEYC_MOUSEDOWN1_SCROLLBAR_SLIDER: key_code = 17179869447;
pub(crate) const KEYC_MOUSEDOWN1_SCROLLBAR_UP: key_code = 17179869446;
pub(crate) const KEYC_MOUSEDOWN1_STATUS: key_code = 17179869441;
pub(crate) const KEYC_MOUSEDOWN1_STATUS_DEFAULT: key_code = 17179869444;
pub(crate) const KEYC_MOUSEDOWN1_STATUS_LEFT: key_code = 17179869442;
pub(crate) const KEYC_MOUSEDOWN1_STATUS_RIGHT: key_code = 17179869443;
pub(crate) const KEYC_MOUSEDOWN2_BORDER: key_code = 17179869701;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL0: key_code = 17179869706;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL1: key_code = 17179869707;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL2: key_code = 17179869708;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL3: key_code = 17179869709;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL4: key_code = 17179869710;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL5: key_code = 17179869711;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL6: key_code = 17179869712;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL7: key_code = 17179869713;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL8: key_code = 17179869714;
pub(crate) const KEYC_MOUSEDOWN2_CONTROL9: key_code = 17179869715;
pub(crate) const KEYC_MOUSEDOWN2_EMPTY: key_code = 17179869705;
pub(crate) const KEYC_MOUSEDOWN2_PANE: key_code = 17179869696;
pub(crate) const KEYC_MOUSEDOWN2_SCROLLBAR_DOWN: key_code = 17179869704;
pub(crate) const KEYC_MOUSEDOWN2_SCROLLBAR_SLIDER: key_code = 17179869703;
pub(crate) const KEYC_MOUSEDOWN2_SCROLLBAR_UP: key_code = 17179869702;
pub(crate) const KEYC_MOUSEDOWN2_STATUS: key_code = 17179869697;
pub(crate) const KEYC_MOUSEDOWN2_STATUS_DEFAULT: key_code = 17179869700;
pub(crate) const KEYC_MOUSEDOWN2_STATUS_LEFT: key_code = 17179869698;
pub(crate) const KEYC_MOUSEDOWN2_STATUS_RIGHT: key_code = 17179869699;
pub(crate) const KEYC_MOUSEDOWN3_BORDER: key_code = 17179869957;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL0: key_code = 17179869962;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL1: key_code = 17179869963;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL2: key_code = 17179869964;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL3: key_code = 17179869965;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL4: key_code = 17179869966;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL5: key_code = 17179869967;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL6: key_code = 17179869968;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL7: key_code = 17179869969;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL8: key_code = 17179869970;
pub(crate) const KEYC_MOUSEDOWN3_CONTROL9: key_code = 17179869971;
pub(crate) const KEYC_MOUSEDOWN3_EMPTY: key_code = 17179869961;
pub(crate) const KEYC_MOUSEDOWN3_PANE: key_code = 17179869952;
pub(crate) const KEYC_MOUSEDOWN3_SCROLLBAR_DOWN: key_code = 17179869960;
pub(crate) const KEYC_MOUSEDOWN3_SCROLLBAR_SLIDER: key_code = 17179869959;
pub(crate) const KEYC_MOUSEDOWN3_SCROLLBAR_UP: key_code = 17179869958;
pub(crate) const KEYC_MOUSEDOWN3_STATUS: key_code = 17179869953;
pub(crate) const KEYC_MOUSEDOWN3_STATUS_DEFAULT: key_code = 17179869956;
pub(crate) const KEYC_MOUSEDOWN3_STATUS_LEFT: key_code = 17179869954;
pub(crate) const KEYC_MOUSEDOWN3_STATUS_RIGHT: key_code = 17179869955;
pub(crate) const KEYC_MOUSEDOWN6_BORDER: key_code = 17179870725;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL0: key_code = 17179870730;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL1: key_code = 17179870731;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL2: key_code = 17179870732;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL3: key_code = 17179870733;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL4: key_code = 17179870734;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL5: key_code = 17179870735;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL6: key_code = 17179870736;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL7: key_code = 17179870737;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL8: key_code = 17179870738;
pub(crate) const KEYC_MOUSEDOWN6_CONTROL9: key_code = 17179870739;
pub(crate) const KEYC_MOUSEDOWN6_EMPTY: key_code = 17179870729;
pub(crate) const KEYC_MOUSEDOWN6_PANE: key_code = 17179870720;
pub(crate) const KEYC_MOUSEDOWN6_SCROLLBAR_DOWN: key_code = 17179870728;
pub(crate) const KEYC_MOUSEDOWN6_SCROLLBAR_SLIDER: key_code = 17179870727;
pub(crate) const KEYC_MOUSEDOWN6_SCROLLBAR_UP: key_code = 17179870726;
pub(crate) const KEYC_MOUSEDOWN6_STATUS: key_code = 17179870721;
pub(crate) const KEYC_MOUSEDOWN6_STATUS_DEFAULT: key_code = 17179870724;
pub(crate) const KEYC_MOUSEDOWN6_STATUS_LEFT: key_code = 17179870722;
pub(crate) const KEYC_MOUSEDOWN6_STATUS_RIGHT: key_code = 17179870723;
pub(crate) const KEYC_MOUSEDOWN7_BORDER: key_code = 17179870981;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL0: key_code = 17179870986;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL1: key_code = 17179870987;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL2: key_code = 17179870988;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL3: key_code = 17179870989;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL4: key_code = 17179870990;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL5: key_code = 17179870991;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL6: key_code = 17179870992;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL7: key_code = 17179870993;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL8: key_code = 17179870994;
pub(crate) const KEYC_MOUSEDOWN7_CONTROL9: key_code = 17179870995;
pub(crate) const KEYC_MOUSEDOWN7_EMPTY: key_code = 17179870985;
pub(crate) const KEYC_MOUSEDOWN7_PANE: key_code = 17179870976;
pub(crate) const KEYC_MOUSEDOWN7_SCROLLBAR_DOWN: key_code = 17179870984;
pub(crate) const KEYC_MOUSEDOWN7_SCROLLBAR_SLIDER: key_code = 17179870983;
pub(crate) const KEYC_MOUSEDOWN7_SCROLLBAR_UP: key_code = 17179870982;
pub(crate) const KEYC_MOUSEDOWN7_STATUS: key_code = 17179870977;
pub(crate) const KEYC_MOUSEDOWN7_STATUS_DEFAULT: key_code = 17179870980;
pub(crate) const KEYC_MOUSEDOWN7_STATUS_LEFT: key_code = 17179870978;
pub(crate) const KEYC_MOUSEDOWN7_STATUS_RIGHT: key_code = 17179870979;
pub(crate) const KEYC_MOUSEDOWN8_BORDER: key_code = 17179871237;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL0: key_code = 17179871242;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL1: key_code = 17179871243;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL2: key_code = 17179871244;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL3: key_code = 17179871245;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL4: key_code = 17179871246;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL5: key_code = 17179871247;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL6: key_code = 17179871248;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL7: key_code = 17179871249;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL8: key_code = 17179871250;
pub(crate) const KEYC_MOUSEDOWN8_CONTROL9: key_code = 17179871251;
pub(crate) const KEYC_MOUSEDOWN8_EMPTY: key_code = 17179871241;
pub(crate) const KEYC_MOUSEDOWN8_PANE: key_code = 17179871232;
pub(crate) const KEYC_MOUSEDOWN8_SCROLLBAR_DOWN: key_code = 17179871240;
pub(crate) const KEYC_MOUSEDOWN8_SCROLLBAR_SLIDER: key_code = 17179871239;
pub(crate) const KEYC_MOUSEDOWN8_SCROLLBAR_UP: key_code = 17179871238;
pub(crate) const KEYC_MOUSEDOWN8_STATUS: key_code = 17179871233;
pub(crate) const KEYC_MOUSEDOWN8_STATUS_DEFAULT: key_code = 17179871236;
pub(crate) const KEYC_MOUSEDOWN8_STATUS_LEFT: key_code = 17179871234;
pub(crate) const KEYC_MOUSEDOWN8_STATUS_RIGHT: key_code = 17179871235;
pub(crate) const KEYC_MOUSEDOWN9_BORDER: key_code = 17179871493;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL0: key_code = 17179871498;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL1: key_code = 17179871499;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL2: key_code = 17179871500;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL3: key_code = 17179871501;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL4: key_code = 17179871502;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL5: key_code = 17179871503;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL6: key_code = 17179871504;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL7: key_code = 17179871505;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL8: key_code = 17179871506;
pub(crate) const KEYC_MOUSEDOWN9_CONTROL9: key_code = 17179871507;
pub(crate) const KEYC_MOUSEDOWN9_EMPTY: key_code = 17179871497;
pub(crate) const KEYC_MOUSEDOWN9_PANE: key_code = 17179871488;
pub(crate) const KEYC_MOUSEDOWN9_SCROLLBAR_DOWN: key_code = 17179871496;
pub(crate) const KEYC_MOUSEDOWN9_SCROLLBAR_SLIDER: key_code = 17179871495;
pub(crate) const KEYC_MOUSEDOWN9_SCROLLBAR_UP: key_code = 17179871494;
pub(crate) const KEYC_MOUSEDOWN9_STATUS: key_code = 17179871489;
pub(crate) const KEYC_MOUSEDOWN9_STATUS_DEFAULT: key_code = 17179871492;
pub(crate) const KEYC_MOUSEDOWN9_STATUS_LEFT: key_code = 17179871490;
pub(crate) const KEYC_MOUSEDOWN9_STATUS_RIGHT: key_code = 17179871491;
pub(crate) const KEYC_MOUSEDRAG10_BORDER: key_code = 25769806341;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL0: key_code = 25769806346;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL1: key_code = 25769806347;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL2: key_code = 25769806348;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL3: key_code = 25769806349;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL4: key_code = 25769806350;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL5: key_code = 25769806351;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL6: key_code = 25769806352;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL7: key_code = 25769806353;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL8: key_code = 25769806354;
pub(crate) const KEYC_MOUSEDRAG10_CONTROL9: key_code = 25769806355;
pub(crate) const KEYC_MOUSEDRAG10_EMPTY: key_code = 25769806345;
pub(crate) const KEYC_MOUSEDRAG10_PANE: key_code = 25769806336;
pub(crate) const KEYC_MOUSEDRAG10_SCROLLBAR_DOWN: key_code = 25769806344;
pub(crate) const KEYC_MOUSEDRAG10_SCROLLBAR_SLIDER: key_code = 25769806343;
pub(crate) const KEYC_MOUSEDRAG10_SCROLLBAR_UP: key_code = 25769806342;
pub(crate) const KEYC_MOUSEDRAG10_STATUS: key_code = 25769806337;
pub(crate) const KEYC_MOUSEDRAG10_STATUS_DEFAULT: key_code = 25769806340;
pub(crate) const KEYC_MOUSEDRAG10_STATUS_LEFT: key_code = 25769806338;
pub(crate) const KEYC_MOUSEDRAG10_STATUS_RIGHT: key_code = 25769806339;
pub(crate) const KEYC_MOUSEDRAG11_BORDER: key_code = 25769806597;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL0: key_code = 25769806602;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL1: key_code = 25769806603;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL2: key_code = 25769806604;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL3: key_code = 25769806605;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL4: key_code = 25769806606;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL5: key_code = 25769806607;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL6: key_code = 25769806608;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL7: key_code = 25769806609;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL8: key_code = 25769806610;
pub(crate) const KEYC_MOUSEDRAG11_CONTROL9: key_code = 25769806611;
pub(crate) const KEYC_MOUSEDRAG11_EMPTY: key_code = 25769806601;
pub(crate) const KEYC_MOUSEDRAG11_PANE: key_code = 25769806592;
pub(crate) const KEYC_MOUSEDRAG11_SCROLLBAR_DOWN: key_code = 25769806600;
pub(crate) const KEYC_MOUSEDRAG11_SCROLLBAR_SLIDER: key_code = 25769806599;
pub(crate) const KEYC_MOUSEDRAG11_SCROLLBAR_UP: key_code = 25769806598;
pub(crate) const KEYC_MOUSEDRAG11_STATUS: key_code = 25769806593;
pub(crate) const KEYC_MOUSEDRAG11_STATUS_DEFAULT: key_code = 25769806596;
pub(crate) const KEYC_MOUSEDRAG11_STATUS_LEFT: key_code = 25769806594;
pub(crate) const KEYC_MOUSEDRAG11_STATUS_RIGHT: key_code = 25769806595;
pub(crate) const KEYC_MOUSEDRAG1_BORDER: key_code = 25769804037;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL0: key_code = 25769804042;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL1: key_code = 25769804043;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL2: key_code = 25769804044;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL3: key_code = 25769804045;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL4: key_code = 25769804046;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL5: key_code = 25769804047;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL6: key_code = 25769804048;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL7: key_code = 25769804049;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL8: key_code = 25769804050;
pub(crate) const KEYC_MOUSEDRAG1_CONTROL9: key_code = 25769804051;
pub(crate) const KEYC_MOUSEDRAG1_EMPTY: key_code = 25769804041;
pub(crate) const KEYC_MOUSEDRAG1_PANE: key_code = 25769804032;
pub(crate) const KEYC_MOUSEDRAG1_SCROLLBAR_DOWN: key_code = 25769804040;
pub(crate) const KEYC_MOUSEDRAG1_SCROLLBAR_SLIDER: key_code = 25769804039;
pub(crate) const KEYC_MOUSEDRAG1_SCROLLBAR_UP: key_code = 25769804038;
pub(crate) const KEYC_MOUSEDRAG1_STATUS: key_code = 25769804033;
pub(crate) const KEYC_MOUSEDRAG1_STATUS_DEFAULT: key_code = 25769804036;
pub(crate) const KEYC_MOUSEDRAG1_STATUS_LEFT: key_code = 25769804034;
pub(crate) const KEYC_MOUSEDRAG1_STATUS_RIGHT: key_code = 25769804035;
pub(crate) const KEYC_MOUSEDRAG2_BORDER: key_code = 25769804293;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL0: key_code = 25769804298;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL1: key_code = 25769804299;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL2: key_code = 25769804300;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL3: key_code = 25769804301;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL4: key_code = 25769804302;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL5: key_code = 25769804303;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL6: key_code = 25769804304;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL7: key_code = 25769804305;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL8: key_code = 25769804306;
pub(crate) const KEYC_MOUSEDRAG2_CONTROL9: key_code = 25769804307;
pub(crate) const KEYC_MOUSEDRAG2_EMPTY: key_code = 25769804297;
pub(crate) const KEYC_MOUSEDRAG2_PANE: key_code = 25769804288;
pub(crate) const KEYC_MOUSEDRAG2_SCROLLBAR_DOWN: key_code = 25769804296;
pub(crate) const KEYC_MOUSEDRAG2_SCROLLBAR_SLIDER: key_code = 25769804295;
pub(crate) const KEYC_MOUSEDRAG2_SCROLLBAR_UP: key_code = 25769804294;
pub(crate) const KEYC_MOUSEDRAG2_STATUS: key_code = 25769804289;
pub(crate) const KEYC_MOUSEDRAG2_STATUS_DEFAULT: key_code = 25769804292;
pub(crate) const KEYC_MOUSEDRAG2_STATUS_LEFT: key_code = 25769804290;
pub(crate) const KEYC_MOUSEDRAG2_STATUS_RIGHT: key_code = 25769804291;
pub(crate) const KEYC_MOUSEDRAG3_BORDER: key_code = 25769804549;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL0: key_code = 25769804554;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL1: key_code = 25769804555;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL2: key_code = 25769804556;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL3: key_code = 25769804557;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL4: key_code = 25769804558;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL5: key_code = 25769804559;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL6: key_code = 25769804560;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL7: key_code = 25769804561;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL8: key_code = 25769804562;
pub(crate) const KEYC_MOUSEDRAG3_CONTROL9: key_code = 25769804563;
pub(crate) const KEYC_MOUSEDRAG3_EMPTY: key_code = 25769804553;
pub(crate) const KEYC_MOUSEDRAG3_PANE: key_code = 25769804544;
pub(crate) const KEYC_MOUSEDRAG3_SCROLLBAR_DOWN: key_code = 25769804552;
pub(crate) const KEYC_MOUSEDRAG3_SCROLLBAR_SLIDER: key_code = 25769804551;
pub(crate) const KEYC_MOUSEDRAG3_SCROLLBAR_UP: key_code = 25769804550;
pub(crate) const KEYC_MOUSEDRAG3_STATUS: key_code = 25769804545;
pub(crate) const KEYC_MOUSEDRAG3_STATUS_DEFAULT: key_code = 25769804548;
pub(crate) const KEYC_MOUSEDRAG3_STATUS_LEFT: key_code = 25769804546;
pub(crate) const KEYC_MOUSEDRAG3_STATUS_RIGHT: key_code = 25769804547;
pub(crate) const KEYC_MOUSEDRAG6_BORDER: key_code = 25769805317;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL0: key_code = 25769805322;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL1: key_code = 25769805323;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL2: key_code = 25769805324;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL3: key_code = 25769805325;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL4: key_code = 25769805326;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL5: key_code = 25769805327;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL6: key_code = 25769805328;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL7: key_code = 25769805329;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL8: key_code = 25769805330;
pub(crate) const KEYC_MOUSEDRAG6_CONTROL9: key_code = 25769805331;
pub(crate) const KEYC_MOUSEDRAG6_EMPTY: key_code = 25769805321;
pub(crate) const KEYC_MOUSEDRAG6_PANE: key_code = 25769805312;
pub(crate) const KEYC_MOUSEDRAG6_SCROLLBAR_DOWN: key_code = 25769805320;
pub(crate) const KEYC_MOUSEDRAG6_SCROLLBAR_SLIDER: key_code = 25769805319;
pub(crate) const KEYC_MOUSEDRAG6_SCROLLBAR_UP: key_code = 25769805318;
pub(crate) const KEYC_MOUSEDRAG6_STATUS: key_code = 25769805313;
pub(crate) const KEYC_MOUSEDRAG6_STATUS_DEFAULT: key_code = 25769805316;
pub(crate) const KEYC_MOUSEDRAG6_STATUS_LEFT: key_code = 25769805314;
pub(crate) const KEYC_MOUSEDRAG6_STATUS_RIGHT: key_code = 25769805315;
pub(crate) const KEYC_MOUSEDRAG7_BORDER: key_code = 25769805573;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL0: key_code = 25769805578;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL1: key_code = 25769805579;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL2: key_code = 25769805580;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL3: key_code = 25769805581;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL4: key_code = 25769805582;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL5: key_code = 25769805583;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL6: key_code = 25769805584;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL7: key_code = 25769805585;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL8: key_code = 25769805586;
pub(crate) const KEYC_MOUSEDRAG7_CONTROL9: key_code = 25769805587;
pub(crate) const KEYC_MOUSEDRAG7_EMPTY: key_code = 25769805577;
pub(crate) const KEYC_MOUSEDRAG7_PANE: key_code = 25769805568;
pub(crate) const KEYC_MOUSEDRAG7_SCROLLBAR_DOWN: key_code = 25769805576;
pub(crate) const KEYC_MOUSEDRAG7_SCROLLBAR_SLIDER: key_code = 25769805575;
pub(crate) const KEYC_MOUSEDRAG7_SCROLLBAR_UP: key_code = 25769805574;
pub(crate) const KEYC_MOUSEDRAG7_STATUS: key_code = 25769805569;
pub(crate) const KEYC_MOUSEDRAG7_STATUS_DEFAULT: key_code = 25769805572;
pub(crate) const KEYC_MOUSEDRAG7_STATUS_LEFT: key_code = 25769805570;
pub(crate) const KEYC_MOUSEDRAG7_STATUS_RIGHT: key_code = 25769805571;
pub(crate) const KEYC_MOUSEDRAG8_BORDER: key_code = 25769805829;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL0: key_code = 25769805834;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL1: key_code = 25769805835;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL2: key_code = 25769805836;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL3: key_code = 25769805837;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL4: key_code = 25769805838;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL5: key_code = 25769805839;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL6: key_code = 25769805840;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL7: key_code = 25769805841;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL8: key_code = 25769805842;
pub(crate) const KEYC_MOUSEDRAG8_CONTROL9: key_code = 25769805843;
pub(crate) const KEYC_MOUSEDRAG8_EMPTY: key_code = 25769805833;
pub(crate) const KEYC_MOUSEDRAG8_PANE: key_code = 25769805824;
pub(crate) const KEYC_MOUSEDRAG8_SCROLLBAR_DOWN: key_code = 25769805832;
pub(crate) const KEYC_MOUSEDRAG8_SCROLLBAR_SLIDER: key_code = 25769805831;
pub(crate) const KEYC_MOUSEDRAG8_SCROLLBAR_UP: key_code = 25769805830;
pub(crate) const KEYC_MOUSEDRAG8_STATUS: key_code = 25769805825;
pub(crate) const KEYC_MOUSEDRAG8_STATUS_DEFAULT: key_code = 25769805828;
pub(crate) const KEYC_MOUSEDRAG8_STATUS_LEFT: key_code = 25769805826;
pub(crate) const KEYC_MOUSEDRAG8_STATUS_RIGHT: key_code = 25769805827;
pub(crate) const KEYC_MOUSEDRAG9_BORDER: key_code = 25769806085;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL0: key_code = 25769806090;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL1: key_code = 25769806091;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL2: key_code = 25769806092;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL3: key_code = 25769806093;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL4: key_code = 25769806094;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL5: key_code = 25769806095;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL6: key_code = 25769806096;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL7: key_code = 25769806097;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL8: key_code = 25769806098;
pub(crate) const KEYC_MOUSEDRAG9_CONTROL9: key_code = 25769806099;
pub(crate) const KEYC_MOUSEDRAG9_EMPTY: key_code = 25769806089;
pub(crate) const KEYC_MOUSEDRAG9_PANE: key_code = 25769806080;
pub(crate) const KEYC_MOUSEDRAG9_SCROLLBAR_DOWN: key_code = 25769806088;
pub(crate) const KEYC_MOUSEDRAG9_SCROLLBAR_SLIDER: key_code = 25769806087;
pub(crate) const KEYC_MOUSEDRAG9_SCROLLBAR_UP: key_code = 25769806086;
pub(crate) const KEYC_MOUSEDRAG9_STATUS: key_code = 25769806081;
pub(crate) const KEYC_MOUSEDRAG9_STATUS_DEFAULT: key_code = 25769806084;
pub(crate) const KEYC_MOUSEDRAG9_STATUS_LEFT: key_code = 25769806082;
pub(crate) const KEYC_MOUSEDRAG9_STATUS_RIGHT: key_code = 25769806083;
pub(crate) const KEYC_MOUSEDRAGEND10_BORDER: key_code = 30064773637;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL0: key_code = 30064773642;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL1: key_code = 30064773643;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL2: key_code = 30064773644;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL3: key_code = 30064773645;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL4: key_code = 30064773646;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL5: key_code = 30064773647;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL6: key_code = 30064773648;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL7: key_code = 30064773649;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL8: key_code = 30064773650;
pub(crate) const KEYC_MOUSEDRAGEND10_CONTROL9: key_code = 30064773651;
pub(crate) const KEYC_MOUSEDRAGEND10_EMPTY: key_code = 30064773641;
pub(crate) const KEYC_MOUSEDRAGEND10_PANE: key_code = 30064773632;
pub(crate) const KEYC_MOUSEDRAGEND10_SCROLLBAR_DOWN: key_code = 30064773640;
pub(crate) const KEYC_MOUSEDRAGEND10_SCROLLBAR_SLIDER: key_code = 30064773639;
pub(crate) const KEYC_MOUSEDRAGEND10_SCROLLBAR_UP: key_code = 30064773638;
pub(crate) const KEYC_MOUSEDRAGEND10_STATUS: key_code = 30064773633;
pub(crate) const KEYC_MOUSEDRAGEND10_STATUS_DEFAULT: key_code = 30064773636;
pub(crate) const KEYC_MOUSEDRAGEND10_STATUS_LEFT: key_code = 30064773634;
pub(crate) const KEYC_MOUSEDRAGEND10_STATUS_RIGHT: key_code = 30064773635;
pub(crate) const KEYC_MOUSEDRAGEND11_BORDER: key_code = 30064773893;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL0: key_code = 30064773898;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL1: key_code = 30064773899;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL2: key_code = 30064773900;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL3: key_code = 30064773901;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL4: key_code = 30064773902;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL5: key_code = 30064773903;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL6: key_code = 30064773904;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL7: key_code = 30064773905;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL8: key_code = 30064773906;
pub(crate) const KEYC_MOUSEDRAGEND11_CONTROL9: key_code = 30064773907;
pub(crate) const KEYC_MOUSEDRAGEND11_EMPTY: key_code = 30064773897;
pub(crate) const KEYC_MOUSEDRAGEND11_PANE: key_code = 30064773888;
pub(crate) const KEYC_MOUSEDRAGEND11_SCROLLBAR_DOWN: key_code = 30064773896;
pub(crate) const KEYC_MOUSEDRAGEND11_SCROLLBAR_SLIDER: key_code = 30064773895;
pub(crate) const KEYC_MOUSEDRAGEND11_SCROLLBAR_UP: key_code = 30064773894;
pub(crate) const KEYC_MOUSEDRAGEND11_STATUS: key_code = 30064773889;
pub(crate) const KEYC_MOUSEDRAGEND11_STATUS_DEFAULT: key_code = 30064773892;
pub(crate) const KEYC_MOUSEDRAGEND11_STATUS_LEFT: key_code = 30064773890;
pub(crate) const KEYC_MOUSEDRAGEND11_STATUS_RIGHT: key_code = 30064773891;
pub(crate) const KEYC_MOUSEDRAGEND1_BORDER: key_code = 30064771333;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL0: key_code = 30064771338;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL1: key_code = 30064771339;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL2: key_code = 30064771340;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL3: key_code = 30064771341;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL4: key_code = 30064771342;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL5: key_code = 30064771343;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL6: key_code = 30064771344;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL7: key_code = 30064771345;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL8: key_code = 30064771346;
pub(crate) const KEYC_MOUSEDRAGEND1_CONTROL9: key_code = 30064771347;
pub(crate) const KEYC_MOUSEDRAGEND1_EMPTY: key_code = 30064771337;
pub(crate) const KEYC_MOUSEDRAGEND1_PANE: key_code = 30064771328;
pub(crate) const KEYC_MOUSEDRAGEND1_SCROLLBAR_DOWN: key_code = 30064771336;
pub(crate) const KEYC_MOUSEDRAGEND1_SCROLLBAR_SLIDER: key_code = 30064771335;
pub(crate) const KEYC_MOUSEDRAGEND1_SCROLLBAR_UP: key_code = 30064771334;
pub(crate) const KEYC_MOUSEDRAGEND1_STATUS: key_code = 30064771329;
pub(crate) const KEYC_MOUSEDRAGEND1_STATUS_DEFAULT: key_code = 30064771332;
pub(crate) const KEYC_MOUSEDRAGEND1_STATUS_LEFT: key_code = 30064771330;
pub(crate) const KEYC_MOUSEDRAGEND1_STATUS_RIGHT: key_code = 30064771331;
pub(crate) const KEYC_MOUSEDRAGEND2_BORDER: key_code = 30064771589;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL0: key_code = 30064771594;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL1: key_code = 30064771595;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL2: key_code = 30064771596;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL3: key_code = 30064771597;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL4: key_code = 30064771598;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL5: key_code = 30064771599;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL6: key_code = 30064771600;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL7: key_code = 30064771601;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL8: key_code = 30064771602;
pub(crate) const KEYC_MOUSEDRAGEND2_CONTROL9: key_code = 30064771603;
pub(crate) const KEYC_MOUSEDRAGEND2_EMPTY: key_code = 30064771593;
pub(crate) const KEYC_MOUSEDRAGEND2_PANE: key_code = 30064771584;
pub(crate) const KEYC_MOUSEDRAGEND2_SCROLLBAR_DOWN: key_code = 30064771592;
pub(crate) const KEYC_MOUSEDRAGEND2_SCROLLBAR_SLIDER: key_code = 30064771591;
pub(crate) const KEYC_MOUSEDRAGEND2_SCROLLBAR_UP: key_code = 30064771590;
pub(crate) const KEYC_MOUSEDRAGEND2_STATUS: key_code = 30064771585;
pub(crate) const KEYC_MOUSEDRAGEND2_STATUS_DEFAULT: key_code = 30064771588;
pub(crate) const KEYC_MOUSEDRAGEND2_STATUS_LEFT: key_code = 30064771586;
pub(crate) const KEYC_MOUSEDRAGEND2_STATUS_RIGHT: key_code = 30064771587;
pub(crate) const KEYC_MOUSEDRAGEND3_BORDER: key_code = 30064771845;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL0: key_code = 30064771850;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL1: key_code = 30064771851;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL2: key_code = 30064771852;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL3: key_code = 30064771853;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL4: key_code = 30064771854;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL5: key_code = 30064771855;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL6: key_code = 30064771856;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL7: key_code = 30064771857;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL8: key_code = 30064771858;
pub(crate) const KEYC_MOUSEDRAGEND3_CONTROL9: key_code = 30064771859;
pub(crate) const KEYC_MOUSEDRAGEND3_EMPTY: key_code = 30064771849;
pub(crate) const KEYC_MOUSEDRAGEND3_PANE: key_code = 30064771840;
pub(crate) const KEYC_MOUSEDRAGEND3_SCROLLBAR_DOWN: key_code = 30064771848;
pub(crate) const KEYC_MOUSEDRAGEND3_SCROLLBAR_SLIDER: key_code = 30064771847;
pub(crate) const KEYC_MOUSEDRAGEND3_SCROLLBAR_UP: key_code = 30064771846;
pub(crate) const KEYC_MOUSEDRAGEND3_STATUS: key_code = 30064771841;
pub(crate) const KEYC_MOUSEDRAGEND3_STATUS_DEFAULT: key_code = 30064771844;
pub(crate) const KEYC_MOUSEDRAGEND3_STATUS_LEFT: key_code = 30064771842;
pub(crate) const KEYC_MOUSEDRAGEND3_STATUS_RIGHT: key_code = 30064771843;
pub(crate) const KEYC_MOUSEDRAGEND6_BORDER: key_code = 30064772613;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL0: key_code = 30064772618;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL1: key_code = 30064772619;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL2: key_code = 30064772620;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL3: key_code = 30064772621;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL4: key_code = 30064772622;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL5: key_code = 30064772623;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL6: key_code = 30064772624;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL7: key_code = 30064772625;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL8: key_code = 30064772626;
pub(crate) const KEYC_MOUSEDRAGEND6_CONTROL9: key_code = 30064772627;
pub(crate) const KEYC_MOUSEDRAGEND6_EMPTY: key_code = 30064772617;
pub(crate) const KEYC_MOUSEDRAGEND6_PANE: key_code = 30064772608;
pub(crate) const KEYC_MOUSEDRAGEND6_SCROLLBAR_DOWN: key_code = 30064772616;
pub(crate) const KEYC_MOUSEDRAGEND6_SCROLLBAR_SLIDER: key_code = 30064772615;
pub(crate) const KEYC_MOUSEDRAGEND6_SCROLLBAR_UP: key_code = 30064772614;
pub(crate) const KEYC_MOUSEDRAGEND6_STATUS: key_code = 30064772609;
pub(crate) const KEYC_MOUSEDRAGEND6_STATUS_DEFAULT: key_code = 30064772612;
pub(crate) const KEYC_MOUSEDRAGEND6_STATUS_LEFT: key_code = 30064772610;
pub(crate) const KEYC_MOUSEDRAGEND6_STATUS_RIGHT: key_code = 30064772611;
pub(crate) const KEYC_MOUSEDRAGEND7_BORDER: key_code = 30064772869;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL0: key_code = 30064772874;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL1: key_code = 30064772875;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL2: key_code = 30064772876;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL3: key_code = 30064772877;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL4: key_code = 30064772878;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL5: key_code = 30064772879;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL6: key_code = 30064772880;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL7: key_code = 30064772881;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL8: key_code = 30064772882;
pub(crate) const KEYC_MOUSEDRAGEND7_CONTROL9: key_code = 30064772883;
pub(crate) const KEYC_MOUSEDRAGEND7_EMPTY: key_code = 30064772873;
pub(crate) const KEYC_MOUSEDRAGEND7_PANE: key_code = 30064772864;
pub(crate) const KEYC_MOUSEDRAGEND7_SCROLLBAR_DOWN: key_code = 30064772872;
pub(crate) const KEYC_MOUSEDRAGEND7_SCROLLBAR_SLIDER: key_code = 30064772871;
pub(crate) const KEYC_MOUSEDRAGEND7_SCROLLBAR_UP: key_code = 30064772870;
pub(crate) const KEYC_MOUSEDRAGEND7_STATUS: key_code = 30064772865;
pub(crate) const KEYC_MOUSEDRAGEND7_STATUS_DEFAULT: key_code = 30064772868;
pub(crate) const KEYC_MOUSEDRAGEND7_STATUS_LEFT: key_code = 30064772866;
pub(crate) const KEYC_MOUSEDRAGEND7_STATUS_RIGHT: key_code = 30064772867;
pub(crate) const KEYC_MOUSEDRAGEND8_BORDER: key_code = 30064773125;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL0: key_code = 30064773130;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL1: key_code = 30064773131;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL2: key_code = 30064773132;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL3: key_code = 30064773133;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL4: key_code = 30064773134;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL5: key_code = 30064773135;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL6: key_code = 30064773136;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL7: key_code = 30064773137;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL8: key_code = 30064773138;
pub(crate) const KEYC_MOUSEDRAGEND8_CONTROL9: key_code = 30064773139;
pub(crate) const KEYC_MOUSEDRAGEND8_EMPTY: key_code = 30064773129;
pub(crate) const KEYC_MOUSEDRAGEND8_PANE: key_code = 30064773120;
pub(crate) const KEYC_MOUSEDRAGEND8_SCROLLBAR_DOWN: key_code = 30064773128;
pub(crate) const KEYC_MOUSEDRAGEND8_SCROLLBAR_SLIDER: key_code = 30064773127;
pub(crate) const KEYC_MOUSEDRAGEND8_SCROLLBAR_UP: key_code = 30064773126;
pub(crate) const KEYC_MOUSEDRAGEND8_STATUS: key_code = 30064773121;
pub(crate) const KEYC_MOUSEDRAGEND8_STATUS_DEFAULT: key_code = 30064773124;
pub(crate) const KEYC_MOUSEDRAGEND8_STATUS_LEFT: key_code = 30064773122;
pub(crate) const KEYC_MOUSEDRAGEND8_STATUS_RIGHT: key_code = 30064773123;
pub(crate) const KEYC_MOUSEDRAGEND9_BORDER: key_code = 30064773381;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL0: key_code = 30064773386;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL1: key_code = 30064773387;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL2: key_code = 30064773388;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL3: key_code = 30064773389;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL4: key_code = 30064773390;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL5: key_code = 30064773391;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL6: key_code = 30064773392;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL7: key_code = 30064773393;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL8: key_code = 30064773394;
pub(crate) const KEYC_MOUSEDRAGEND9_CONTROL9: key_code = 30064773395;
pub(crate) const KEYC_MOUSEDRAGEND9_EMPTY: key_code = 30064773385;
pub(crate) const KEYC_MOUSEDRAGEND9_PANE: key_code = 30064773376;
pub(crate) const KEYC_MOUSEDRAGEND9_SCROLLBAR_DOWN: key_code = 30064773384;
pub(crate) const KEYC_MOUSEDRAGEND9_SCROLLBAR_SLIDER: key_code = 30064773383;
pub(crate) const KEYC_MOUSEDRAGEND9_SCROLLBAR_UP: key_code = 30064773382;
pub(crate) const KEYC_MOUSEDRAGEND9_STATUS: key_code = 30064773377;
pub(crate) const KEYC_MOUSEDRAGEND9_STATUS_DEFAULT: key_code = 30064773380;
pub(crate) const KEYC_MOUSEDRAGEND9_STATUS_LEFT: key_code = 30064773378;
pub(crate) const KEYC_MOUSEDRAGEND9_STATUS_RIGHT: key_code = 30064773379;
pub(crate) const KEYC_MOUSEMOVE_BORDER: key_code = 12884901893;
pub(crate) const KEYC_MOUSEMOVE_PANE: key_code = 12884901888;
pub(crate) const KEYC_MOUSEMOVE_STATUS: key_code = 12884901889;
pub(crate) const KEYC_MOUSEMOVE_STATUS_DEFAULT: key_code = 12884901892;
pub(crate) const KEYC_MOUSEMOVE_STATUS_LEFT: key_code = 12884901890;
pub(crate) const KEYC_MOUSEMOVE_STATUS_RIGHT: key_code = 12884901891;
pub(crate) const KEYC_MOUSEUP10_BORDER: key_code = 21474839045;
pub(crate) const KEYC_MOUSEUP10_CONTROL0: key_code = 21474839050;
pub(crate) const KEYC_MOUSEUP10_CONTROL1: key_code = 21474839051;
pub(crate) const KEYC_MOUSEUP10_CONTROL2: key_code = 21474839052;
pub(crate) const KEYC_MOUSEUP10_CONTROL3: key_code = 21474839053;
pub(crate) const KEYC_MOUSEUP10_CONTROL4: key_code = 21474839054;
pub(crate) const KEYC_MOUSEUP10_CONTROL5: key_code = 21474839055;
pub(crate) const KEYC_MOUSEUP10_CONTROL6: key_code = 21474839056;
pub(crate) const KEYC_MOUSEUP10_CONTROL7: key_code = 21474839057;
pub(crate) const KEYC_MOUSEUP10_CONTROL8: key_code = 21474839058;
pub(crate) const KEYC_MOUSEUP10_CONTROL9: key_code = 21474839059;
pub(crate) const KEYC_MOUSEUP10_EMPTY: key_code = 21474839049;
pub(crate) const KEYC_MOUSEUP10_PANE: key_code = 21474839040;
pub(crate) const KEYC_MOUSEUP10_SCROLLBAR_DOWN: key_code = 21474839048;
pub(crate) const KEYC_MOUSEUP10_SCROLLBAR_SLIDER: key_code = 21474839047;
pub(crate) const KEYC_MOUSEUP10_SCROLLBAR_UP: key_code = 21474839046;
pub(crate) const KEYC_MOUSEUP10_STATUS: key_code = 21474839041;
pub(crate) const KEYC_MOUSEUP10_STATUS_DEFAULT: key_code = 21474839044;
pub(crate) const KEYC_MOUSEUP10_STATUS_LEFT: key_code = 21474839042;
pub(crate) const KEYC_MOUSEUP10_STATUS_RIGHT: key_code = 21474839043;
pub(crate) const KEYC_MOUSEUP11_BORDER: key_code = 21474839301;
pub(crate) const KEYC_MOUSEUP11_CONTROL0: key_code = 21474839306;
pub(crate) const KEYC_MOUSEUP11_CONTROL1: key_code = 21474839307;
pub(crate) const KEYC_MOUSEUP11_CONTROL2: key_code = 21474839308;
pub(crate) const KEYC_MOUSEUP11_CONTROL3: key_code = 21474839309;
pub(crate) const KEYC_MOUSEUP11_CONTROL4: key_code = 21474839310;
pub(crate) const KEYC_MOUSEUP11_CONTROL5: key_code = 21474839311;
pub(crate) const KEYC_MOUSEUP11_CONTROL6: key_code = 21474839312;
pub(crate) const KEYC_MOUSEUP11_CONTROL7: key_code = 21474839313;
pub(crate) const KEYC_MOUSEUP11_CONTROL8: key_code = 21474839314;
pub(crate) const KEYC_MOUSEUP11_CONTROL9: key_code = 21474839315;
pub(crate) const KEYC_MOUSEUP11_EMPTY: key_code = 21474839305;
pub(crate) const KEYC_MOUSEUP11_PANE: key_code = 21474839296;
pub(crate) const KEYC_MOUSEUP11_SCROLLBAR_DOWN: key_code = 21474839304;
pub(crate) const KEYC_MOUSEUP11_SCROLLBAR_SLIDER: key_code = 21474839303;
pub(crate) const KEYC_MOUSEUP11_SCROLLBAR_UP: key_code = 21474839302;
pub(crate) const KEYC_MOUSEUP11_STATUS: key_code = 21474839297;
pub(crate) const KEYC_MOUSEUP11_STATUS_DEFAULT: key_code = 21474839300;
pub(crate) const KEYC_MOUSEUP11_STATUS_LEFT: key_code = 21474839298;
pub(crate) const KEYC_MOUSEUP11_STATUS_RIGHT: key_code = 21474839299;
pub(crate) const KEYC_MOUSEUP1_BORDER: key_code = 21474836741;
pub(crate) const KEYC_MOUSEUP1_CONTROL0: key_code = 21474836746;
pub(crate) const KEYC_MOUSEUP1_CONTROL1: key_code = 21474836747;
pub(crate) const KEYC_MOUSEUP1_CONTROL2: key_code = 21474836748;
pub(crate) const KEYC_MOUSEUP1_CONTROL3: key_code = 21474836749;
pub(crate) const KEYC_MOUSEUP1_CONTROL4: key_code = 21474836750;
pub(crate) const KEYC_MOUSEUP1_CONTROL5: key_code = 21474836751;
pub(crate) const KEYC_MOUSEUP1_CONTROL6: key_code = 21474836752;
pub(crate) const KEYC_MOUSEUP1_CONTROL7: key_code = 21474836753;
pub(crate) const KEYC_MOUSEUP1_CONTROL8: key_code = 21474836754;
pub(crate) const KEYC_MOUSEUP1_CONTROL9: key_code = 21474836755;
pub(crate) const KEYC_MOUSEUP1_EMPTY: key_code = 21474836745;
pub(crate) const KEYC_MOUSEUP1_PANE: key_code = 21474836736;
pub(crate) const KEYC_MOUSEUP1_SCROLLBAR_DOWN: key_code = 21474836744;
pub(crate) const KEYC_MOUSEUP1_SCROLLBAR_SLIDER: key_code = 21474836743;
pub(crate) const KEYC_MOUSEUP1_SCROLLBAR_UP: key_code = 21474836742;
pub(crate) const KEYC_MOUSEUP1_STATUS: key_code = 21474836737;
pub(crate) const KEYC_MOUSEUP1_STATUS_DEFAULT: key_code = 21474836740;
pub(crate) const KEYC_MOUSEUP1_STATUS_LEFT: key_code = 21474836738;
pub(crate) const KEYC_MOUSEUP1_STATUS_RIGHT: key_code = 21474836739;
pub(crate) const KEYC_MOUSEUP2_BORDER: key_code = 21474836997;
pub(crate) const KEYC_MOUSEUP2_CONTROL0: key_code = 21474837002;
pub(crate) const KEYC_MOUSEUP2_CONTROL1: key_code = 21474837003;
pub(crate) const KEYC_MOUSEUP2_CONTROL2: key_code = 21474837004;
pub(crate) const KEYC_MOUSEUP2_CONTROL3: key_code = 21474837005;
pub(crate) const KEYC_MOUSEUP2_CONTROL4: key_code = 21474837006;
pub(crate) const KEYC_MOUSEUP2_CONTROL5: key_code = 21474837007;
pub(crate) const KEYC_MOUSEUP2_CONTROL6: key_code = 21474837008;
pub(crate) const KEYC_MOUSEUP2_CONTROL7: key_code = 21474837009;
pub(crate) const KEYC_MOUSEUP2_CONTROL8: key_code = 21474837010;
pub(crate) const KEYC_MOUSEUP2_CONTROL9: key_code = 21474837011;
pub(crate) const KEYC_MOUSEUP2_EMPTY: key_code = 21474837001;
pub(crate) const KEYC_MOUSEUP2_PANE: key_code = 21474836992;
pub(crate) const KEYC_MOUSEUP2_SCROLLBAR_DOWN: key_code = 21474837000;
pub(crate) const KEYC_MOUSEUP2_SCROLLBAR_SLIDER: key_code = 21474836999;
pub(crate) const KEYC_MOUSEUP2_SCROLLBAR_UP: key_code = 21474836998;
pub(crate) const KEYC_MOUSEUP2_STATUS: key_code = 21474836993;
pub(crate) const KEYC_MOUSEUP2_STATUS_DEFAULT: key_code = 21474836996;
pub(crate) const KEYC_MOUSEUP2_STATUS_LEFT: key_code = 21474836994;
pub(crate) const KEYC_MOUSEUP2_STATUS_RIGHT: key_code = 21474836995;
pub(crate) const KEYC_MOUSEUP3_BORDER: key_code = 21474837253;
pub(crate) const KEYC_MOUSEUP3_CONTROL0: key_code = 21474837258;
pub(crate) const KEYC_MOUSEUP3_CONTROL1: key_code = 21474837259;
pub(crate) const KEYC_MOUSEUP3_CONTROL2: key_code = 21474837260;
pub(crate) const KEYC_MOUSEUP3_CONTROL3: key_code = 21474837261;
pub(crate) const KEYC_MOUSEUP3_CONTROL4: key_code = 21474837262;
pub(crate) const KEYC_MOUSEUP3_CONTROL5: key_code = 21474837263;
pub(crate) const KEYC_MOUSEUP3_CONTROL6: key_code = 21474837264;
pub(crate) const KEYC_MOUSEUP3_CONTROL7: key_code = 21474837265;
pub(crate) const KEYC_MOUSEUP3_CONTROL8: key_code = 21474837266;
pub(crate) const KEYC_MOUSEUP3_CONTROL9: key_code = 21474837267;
pub(crate) const KEYC_MOUSEUP3_EMPTY: key_code = 21474837257;
pub(crate) const KEYC_MOUSEUP3_PANE: key_code = 21474837248;
pub(crate) const KEYC_MOUSEUP3_SCROLLBAR_DOWN: key_code = 21474837256;
pub(crate) const KEYC_MOUSEUP3_SCROLLBAR_SLIDER: key_code = 21474837255;
pub(crate) const KEYC_MOUSEUP3_SCROLLBAR_UP: key_code = 21474837254;
pub(crate) const KEYC_MOUSEUP3_STATUS: key_code = 21474837249;
pub(crate) const KEYC_MOUSEUP3_STATUS_DEFAULT: key_code = 21474837252;
pub(crate) const KEYC_MOUSEUP3_STATUS_LEFT: key_code = 21474837250;
pub(crate) const KEYC_MOUSEUP3_STATUS_RIGHT: key_code = 21474837251;
pub(crate) const KEYC_MOUSEUP6_BORDER: key_code = 21474838021;
pub(crate) const KEYC_MOUSEUP6_CONTROL0: key_code = 21474838026;
pub(crate) const KEYC_MOUSEUP6_CONTROL1: key_code = 21474838027;
pub(crate) const KEYC_MOUSEUP6_CONTROL2: key_code = 21474838028;
pub(crate) const KEYC_MOUSEUP6_CONTROL3: key_code = 21474838029;
pub(crate) const KEYC_MOUSEUP6_CONTROL4: key_code = 21474838030;
pub(crate) const KEYC_MOUSEUP6_CONTROL5: key_code = 21474838031;
pub(crate) const KEYC_MOUSEUP6_CONTROL6: key_code = 21474838032;
pub(crate) const KEYC_MOUSEUP6_CONTROL7: key_code = 21474838033;
pub(crate) const KEYC_MOUSEUP6_CONTROL8: key_code = 21474838034;
pub(crate) const KEYC_MOUSEUP6_CONTROL9: key_code = 21474838035;
pub(crate) const KEYC_MOUSEUP6_EMPTY: key_code = 21474838025;
pub(crate) const KEYC_MOUSEUP6_PANE: key_code = 21474838016;
pub(crate) const KEYC_MOUSEUP6_SCROLLBAR_DOWN: key_code = 21474838024;
pub(crate) const KEYC_MOUSEUP6_SCROLLBAR_SLIDER: key_code = 21474838023;
pub(crate) const KEYC_MOUSEUP6_SCROLLBAR_UP: key_code = 21474838022;
pub(crate) const KEYC_MOUSEUP6_STATUS: key_code = 21474838017;
pub(crate) const KEYC_MOUSEUP6_STATUS_DEFAULT: key_code = 21474838020;
pub(crate) const KEYC_MOUSEUP6_STATUS_LEFT: key_code = 21474838018;
pub(crate) const KEYC_MOUSEUP6_STATUS_RIGHT: key_code = 21474838019;
pub(crate) const KEYC_MOUSEUP7_BORDER: key_code = 21474838277;
pub(crate) const KEYC_MOUSEUP7_CONTROL0: key_code = 21474838282;
pub(crate) const KEYC_MOUSEUP7_CONTROL1: key_code = 21474838283;
pub(crate) const KEYC_MOUSEUP7_CONTROL2: key_code = 21474838284;
pub(crate) const KEYC_MOUSEUP7_CONTROL3: key_code = 21474838285;
pub(crate) const KEYC_MOUSEUP7_CONTROL4: key_code = 21474838286;
pub(crate) const KEYC_MOUSEUP7_CONTROL5: key_code = 21474838287;
pub(crate) const KEYC_MOUSEUP7_CONTROL6: key_code = 21474838288;
pub(crate) const KEYC_MOUSEUP7_CONTROL7: key_code = 21474838289;
pub(crate) const KEYC_MOUSEUP7_CONTROL8: key_code = 21474838290;
pub(crate) const KEYC_MOUSEUP7_CONTROL9: key_code = 21474838291;
pub(crate) const KEYC_MOUSEUP7_EMPTY: key_code = 21474838281;
pub(crate) const KEYC_MOUSEUP7_PANE: key_code = 21474838272;
pub(crate) const KEYC_MOUSEUP7_SCROLLBAR_DOWN: key_code = 21474838280;
pub(crate) const KEYC_MOUSEUP7_SCROLLBAR_SLIDER: key_code = 21474838279;
pub(crate) const KEYC_MOUSEUP7_SCROLLBAR_UP: key_code = 21474838278;
pub(crate) const KEYC_MOUSEUP7_STATUS: key_code = 21474838273;
pub(crate) const KEYC_MOUSEUP7_STATUS_DEFAULT: key_code = 21474838276;
pub(crate) const KEYC_MOUSEUP7_STATUS_LEFT: key_code = 21474838274;
pub(crate) const KEYC_MOUSEUP7_STATUS_RIGHT: key_code = 21474838275;
pub(crate) const KEYC_MOUSEUP8_BORDER: key_code = 21474838533;
pub(crate) const KEYC_MOUSEUP8_CONTROL0: key_code = 21474838538;
pub(crate) const KEYC_MOUSEUP8_CONTROL1: key_code = 21474838539;
pub(crate) const KEYC_MOUSEUP8_CONTROL2: key_code = 21474838540;
pub(crate) const KEYC_MOUSEUP8_CONTROL3: key_code = 21474838541;
pub(crate) const KEYC_MOUSEUP8_CONTROL4: key_code = 21474838542;
pub(crate) const KEYC_MOUSEUP8_CONTROL5: key_code = 21474838543;
pub(crate) const KEYC_MOUSEUP8_CONTROL6: key_code = 21474838544;
pub(crate) const KEYC_MOUSEUP8_CONTROL7: key_code = 21474838545;
pub(crate) const KEYC_MOUSEUP8_CONTROL8: key_code = 21474838546;
pub(crate) const KEYC_MOUSEUP8_CONTROL9: key_code = 21474838547;
pub(crate) const KEYC_MOUSEUP8_EMPTY: key_code = 21474838537;
pub(crate) const KEYC_MOUSEUP8_PANE: key_code = 21474838528;
pub(crate) const KEYC_MOUSEUP8_SCROLLBAR_DOWN: key_code = 21474838536;
pub(crate) const KEYC_MOUSEUP8_SCROLLBAR_SLIDER: key_code = 21474838535;
pub(crate) const KEYC_MOUSEUP8_SCROLLBAR_UP: key_code = 21474838534;
pub(crate) const KEYC_MOUSEUP8_STATUS: key_code = 21474838529;
pub(crate) const KEYC_MOUSEUP8_STATUS_DEFAULT: key_code = 21474838532;
pub(crate) const KEYC_MOUSEUP8_STATUS_LEFT: key_code = 21474838530;
pub(crate) const KEYC_MOUSEUP8_STATUS_RIGHT: key_code = 21474838531;
pub(crate) const KEYC_MOUSEUP9_BORDER: key_code = 21474838789;
pub(crate) const KEYC_MOUSEUP9_CONTROL0: key_code = 21474838794;
pub(crate) const KEYC_MOUSEUP9_CONTROL1: key_code = 21474838795;
pub(crate) const KEYC_MOUSEUP9_CONTROL2: key_code = 21474838796;
pub(crate) const KEYC_MOUSEUP9_CONTROL3: key_code = 21474838797;
pub(crate) const KEYC_MOUSEUP9_CONTROL4: key_code = 21474838798;
pub(crate) const KEYC_MOUSEUP9_CONTROL5: key_code = 21474838799;
pub(crate) const KEYC_MOUSEUP9_CONTROL6: key_code = 21474838800;
pub(crate) const KEYC_MOUSEUP9_CONTROL7: key_code = 21474838801;
pub(crate) const KEYC_MOUSEUP9_CONTROL8: key_code = 21474838802;
pub(crate) const KEYC_MOUSEUP9_CONTROL9: key_code = 21474838803;
pub(crate) const KEYC_MOUSEUP9_EMPTY: key_code = 21474838793;
pub(crate) const KEYC_MOUSEUP9_PANE: key_code = 21474838784;
pub(crate) const KEYC_MOUSEUP9_SCROLLBAR_DOWN: key_code = 21474838792;
pub(crate) const KEYC_MOUSEUP9_SCROLLBAR_SLIDER: key_code = 21474838791;
pub(crate) const KEYC_MOUSEUP9_SCROLLBAR_UP: key_code = 21474838790;
pub(crate) const KEYC_MOUSEUP9_STATUS: key_code = 21474838785;
pub(crate) const KEYC_MOUSEUP9_STATUS_DEFAULT: key_code = 21474838788;
pub(crate) const KEYC_MOUSEUP9_STATUS_LEFT: key_code = 21474838786;
pub(crate) const KEYC_MOUSEUP9_STATUS_RIGHT: key_code = 21474838787;
pub(crate) const KEYC_MOUSE_BUTTON_SHIFT: ::core::ffi::c_int = 8;
pub(crate) const KEYC_MOUSE_LOCATION_BORDER: key_code_mouse_location = 5;
pub(crate) const KEYC_MOUSE_LOCATION_CONTROL0: key_code_mouse_location = 10;
pub(crate) const KEYC_MOUSE_LOCATION_EMPTY: key_code_mouse_location = 9;
pub(crate) const KEYC_MOUSE_LOCATION_NOWHERE: key_code_mouse_location = 20;
pub(crate) const KEYC_MOUSE_LOCATION_PANE: key_code_mouse_location = 0;
pub(crate) const KEYC_MOUSE_LOCATION_SCROLLBAR_DOWN: key_code_mouse_location = 8;
pub(crate) const KEYC_MOUSE_LOCATION_SCROLLBAR_SLIDER: key_code_mouse_location = 7;
pub(crate) const KEYC_MOUSE_LOCATION_SCROLLBAR_UP: key_code_mouse_location = 6;
pub(crate) const KEYC_MOUSE_LOCATION_SHIFT: ::core::ffi::c_int = 0;
pub(crate) const KEYC_MOUSE_LOCATION_STATUS: key_code_mouse_location = 1;
pub(crate) const KEYC_MOUSE_LOCATION_STATUS_DEFAULT: key_code_mouse_location = 4;
pub(crate) const KEYC_MOUSE_LOCATION_STATUS_LEFT: key_code_mouse_location = 2;
pub(crate) const KEYC_MOUSE_LOCATION_STATUS_RIGHT: key_code_mouse_location = 3;
pub const KEYC_NONE: key_code = 8589934592;
pub(crate) const KEYC_NPAGE: key_code = 8589934616;
pub(crate) const KEYC_NUSER: ::core::ffi::c_int = 1000;
pub(crate) const KEYC_PASTE_END: key_code = 8589934598;
pub(crate) const KEYC_PASTE_START: key_code = 8589934597;
pub(crate) const KEYC_PPAGE: key_code = 8589934617;
pub(crate) const KEYC_REPORT_DARK_THEME: key_code = 8589934639;
pub(crate) const KEYC_REPORT_LIGHT_THEME: key_code = 8589934640;
pub(crate) const KEYC_RIGHT: key_code = 8589934622;
pub(crate) const KEYC_SECONDCLICK10_BORDER: key_code = 42949675525;
pub(crate) const KEYC_SECONDCLICK10_CONTROL0: key_code = 42949675530;
pub(crate) const KEYC_SECONDCLICK10_CONTROL1: key_code = 42949675531;
pub(crate) const KEYC_SECONDCLICK10_CONTROL2: key_code = 42949675532;
pub(crate) const KEYC_SECONDCLICK10_CONTROL3: key_code = 42949675533;
pub(crate) const KEYC_SECONDCLICK10_CONTROL4: key_code = 42949675534;
pub(crate) const KEYC_SECONDCLICK10_CONTROL5: key_code = 42949675535;
pub(crate) const KEYC_SECONDCLICK10_CONTROL6: key_code = 42949675536;
pub(crate) const KEYC_SECONDCLICK10_CONTROL7: key_code = 42949675537;
pub(crate) const KEYC_SECONDCLICK10_CONTROL8: key_code = 42949675538;
pub(crate) const KEYC_SECONDCLICK10_CONTROL9: key_code = 42949675539;
pub(crate) const KEYC_SECONDCLICK10_EMPTY: key_code = 42949675529;
pub(crate) const KEYC_SECONDCLICK10_PANE: key_code = 42949675520;
pub(crate) const KEYC_SECONDCLICK10_SCROLLBAR_DOWN: key_code = 42949675528;
pub(crate) const KEYC_SECONDCLICK10_SCROLLBAR_SLIDER: key_code = 42949675527;
pub(crate) const KEYC_SECONDCLICK10_SCROLLBAR_UP: key_code = 42949675526;
pub(crate) const KEYC_SECONDCLICK10_STATUS: key_code = 42949675521;
pub(crate) const KEYC_SECONDCLICK10_STATUS_DEFAULT: key_code = 42949675524;
pub(crate) const KEYC_SECONDCLICK10_STATUS_LEFT: key_code = 42949675522;
pub(crate) const KEYC_SECONDCLICK10_STATUS_RIGHT: key_code = 42949675523;
pub(crate) const KEYC_SECONDCLICK11_BORDER: key_code = 42949675781;
pub(crate) const KEYC_SECONDCLICK11_CONTROL0: key_code = 42949675786;
pub(crate) const KEYC_SECONDCLICK11_CONTROL1: key_code = 42949675787;
pub(crate) const KEYC_SECONDCLICK11_CONTROL2: key_code = 42949675788;
pub(crate) const KEYC_SECONDCLICK11_CONTROL3: key_code = 42949675789;
pub(crate) const KEYC_SECONDCLICK11_CONTROL4: key_code = 42949675790;
pub(crate) const KEYC_SECONDCLICK11_CONTROL5: key_code = 42949675791;
pub(crate) const KEYC_SECONDCLICK11_CONTROL6: key_code = 42949675792;
pub(crate) const KEYC_SECONDCLICK11_CONTROL7: key_code = 42949675793;
pub(crate) const KEYC_SECONDCLICK11_CONTROL8: key_code = 42949675794;
pub(crate) const KEYC_SECONDCLICK11_CONTROL9: key_code = 42949675795;
pub(crate) const KEYC_SECONDCLICK11_EMPTY: key_code = 42949675785;
pub(crate) const KEYC_SECONDCLICK11_PANE: key_code = 42949675776;
pub(crate) const KEYC_SECONDCLICK11_SCROLLBAR_DOWN: key_code = 42949675784;
pub(crate) const KEYC_SECONDCLICK11_SCROLLBAR_SLIDER: key_code = 42949675783;
pub(crate) const KEYC_SECONDCLICK11_SCROLLBAR_UP: key_code = 42949675782;
pub(crate) const KEYC_SECONDCLICK11_STATUS: key_code = 42949675777;
pub(crate) const KEYC_SECONDCLICK11_STATUS_DEFAULT: key_code = 42949675780;
pub(crate) const KEYC_SECONDCLICK11_STATUS_LEFT: key_code = 42949675778;
pub(crate) const KEYC_SECONDCLICK11_STATUS_RIGHT: key_code = 42949675779;
pub(crate) const KEYC_SECONDCLICK1_BORDER: key_code = 42949673221;
pub(crate) const KEYC_SECONDCLICK1_CONTROL0: key_code = 42949673226;
pub(crate) const KEYC_SECONDCLICK1_CONTROL1: key_code = 42949673227;
pub(crate) const KEYC_SECONDCLICK1_CONTROL2: key_code = 42949673228;
pub(crate) const KEYC_SECONDCLICK1_CONTROL3: key_code = 42949673229;
pub(crate) const KEYC_SECONDCLICK1_CONTROL4: key_code = 42949673230;
pub(crate) const KEYC_SECONDCLICK1_CONTROL5: key_code = 42949673231;
pub(crate) const KEYC_SECONDCLICK1_CONTROL6: key_code = 42949673232;
pub(crate) const KEYC_SECONDCLICK1_CONTROL7: key_code = 42949673233;
pub(crate) const KEYC_SECONDCLICK1_CONTROL8: key_code = 42949673234;
pub(crate) const KEYC_SECONDCLICK1_CONTROL9: key_code = 42949673235;
pub(crate) const KEYC_SECONDCLICK1_EMPTY: key_code = 42949673225;
pub(crate) const KEYC_SECONDCLICK1_PANE: key_code = 42949673216;
pub(crate) const KEYC_SECONDCLICK1_SCROLLBAR_DOWN: key_code = 42949673224;
pub(crate) const KEYC_SECONDCLICK1_SCROLLBAR_SLIDER: key_code = 42949673223;
pub(crate) const KEYC_SECONDCLICK1_SCROLLBAR_UP: key_code = 42949673222;
pub(crate) const KEYC_SECONDCLICK1_STATUS: key_code = 42949673217;
pub(crate) const KEYC_SECONDCLICK1_STATUS_DEFAULT: key_code = 42949673220;
pub(crate) const KEYC_SECONDCLICK1_STATUS_LEFT: key_code = 42949673218;
pub(crate) const KEYC_SECONDCLICK1_STATUS_RIGHT: key_code = 42949673219;
pub(crate) const KEYC_SECONDCLICK2_BORDER: key_code = 42949673477;
pub(crate) const KEYC_SECONDCLICK2_CONTROL0: key_code = 42949673482;
pub(crate) const KEYC_SECONDCLICK2_CONTROL1: key_code = 42949673483;
pub(crate) const KEYC_SECONDCLICK2_CONTROL2: key_code = 42949673484;
pub(crate) const KEYC_SECONDCLICK2_CONTROL3: key_code = 42949673485;
pub(crate) const KEYC_SECONDCLICK2_CONTROL4: key_code = 42949673486;
pub(crate) const KEYC_SECONDCLICK2_CONTROL5: key_code = 42949673487;
pub(crate) const KEYC_SECONDCLICK2_CONTROL6: key_code = 42949673488;
pub(crate) const KEYC_SECONDCLICK2_CONTROL7: key_code = 42949673489;
pub(crate) const KEYC_SECONDCLICK2_CONTROL8: key_code = 42949673490;
pub(crate) const KEYC_SECONDCLICK2_CONTROL9: key_code = 42949673491;
pub(crate) const KEYC_SECONDCLICK2_EMPTY: key_code = 42949673481;
pub(crate) const KEYC_SECONDCLICK2_PANE: key_code = 42949673472;
pub(crate) const KEYC_SECONDCLICK2_SCROLLBAR_DOWN: key_code = 42949673480;
pub(crate) const KEYC_SECONDCLICK2_SCROLLBAR_SLIDER: key_code = 42949673479;
pub(crate) const KEYC_SECONDCLICK2_SCROLLBAR_UP: key_code = 42949673478;
pub(crate) const KEYC_SECONDCLICK2_STATUS: key_code = 42949673473;
pub(crate) const KEYC_SECONDCLICK2_STATUS_DEFAULT: key_code = 42949673476;
pub(crate) const KEYC_SECONDCLICK2_STATUS_LEFT: key_code = 42949673474;
pub(crate) const KEYC_SECONDCLICK2_STATUS_RIGHT: key_code = 42949673475;
pub(crate) const KEYC_SECONDCLICK3_BORDER: key_code = 42949673733;
pub(crate) const KEYC_SECONDCLICK3_CONTROL0: key_code = 42949673738;
pub(crate) const KEYC_SECONDCLICK3_CONTROL1: key_code = 42949673739;
pub(crate) const KEYC_SECONDCLICK3_CONTROL2: key_code = 42949673740;
pub(crate) const KEYC_SECONDCLICK3_CONTROL3: key_code = 42949673741;
pub(crate) const KEYC_SECONDCLICK3_CONTROL4: key_code = 42949673742;
pub(crate) const KEYC_SECONDCLICK3_CONTROL5: key_code = 42949673743;
pub(crate) const KEYC_SECONDCLICK3_CONTROL6: key_code = 42949673744;
pub(crate) const KEYC_SECONDCLICK3_CONTROL7: key_code = 42949673745;
pub(crate) const KEYC_SECONDCLICK3_CONTROL8: key_code = 42949673746;
pub(crate) const KEYC_SECONDCLICK3_CONTROL9: key_code = 42949673747;
pub(crate) const KEYC_SECONDCLICK3_EMPTY: key_code = 42949673737;
pub(crate) const KEYC_SECONDCLICK3_PANE: key_code = 42949673728;
pub(crate) const KEYC_SECONDCLICK3_SCROLLBAR_DOWN: key_code = 42949673736;
pub(crate) const KEYC_SECONDCLICK3_SCROLLBAR_SLIDER: key_code = 42949673735;
pub(crate) const KEYC_SECONDCLICK3_SCROLLBAR_UP: key_code = 42949673734;
pub(crate) const KEYC_SECONDCLICK3_STATUS: key_code = 42949673729;
pub(crate) const KEYC_SECONDCLICK3_STATUS_DEFAULT: key_code = 42949673732;
pub(crate) const KEYC_SECONDCLICK3_STATUS_LEFT: key_code = 42949673730;
pub(crate) const KEYC_SECONDCLICK3_STATUS_RIGHT: key_code = 42949673731;
pub(crate) const KEYC_SECONDCLICK6_BORDER: key_code = 42949674501;
pub(crate) const KEYC_SECONDCLICK6_CONTROL0: key_code = 42949674506;
pub(crate) const KEYC_SECONDCLICK6_CONTROL1: key_code = 42949674507;
pub(crate) const KEYC_SECONDCLICK6_CONTROL2: key_code = 42949674508;
pub(crate) const KEYC_SECONDCLICK6_CONTROL3: key_code = 42949674509;
pub(crate) const KEYC_SECONDCLICK6_CONTROL4: key_code = 42949674510;
pub(crate) const KEYC_SECONDCLICK6_CONTROL5: key_code = 42949674511;
pub(crate) const KEYC_SECONDCLICK6_CONTROL6: key_code = 42949674512;
pub(crate) const KEYC_SECONDCLICK6_CONTROL7: key_code = 42949674513;
pub(crate) const KEYC_SECONDCLICK6_CONTROL8: key_code = 42949674514;
pub(crate) const KEYC_SECONDCLICK6_CONTROL9: key_code = 42949674515;
pub(crate) const KEYC_SECONDCLICK6_EMPTY: key_code = 42949674505;
pub(crate) const KEYC_SECONDCLICK6_PANE: key_code = 42949674496;
pub(crate) const KEYC_SECONDCLICK6_SCROLLBAR_DOWN: key_code = 42949674504;
pub(crate) const KEYC_SECONDCLICK6_SCROLLBAR_SLIDER: key_code = 42949674503;
pub(crate) const KEYC_SECONDCLICK6_SCROLLBAR_UP: key_code = 42949674502;
pub(crate) const KEYC_SECONDCLICK6_STATUS: key_code = 42949674497;
pub(crate) const KEYC_SECONDCLICK6_STATUS_DEFAULT: key_code = 42949674500;
pub(crate) const KEYC_SECONDCLICK6_STATUS_LEFT: key_code = 42949674498;
pub(crate) const KEYC_SECONDCLICK6_STATUS_RIGHT: key_code = 42949674499;
pub(crate) const KEYC_SECONDCLICK7_BORDER: key_code = 42949674757;
pub(crate) const KEYC_SECONDCLICK7_CONTROL0: key_code = 42949674762;
pub(crate) const KEYC_SECONDCLICK7_CONTROL1: key_code = 42949674763;
pub(crate) const KEYC_SECONDCLICK7_CONTROL2: key_code = 42949674764;
pub(crate) const KEYC_SECONDCLICK7_CONTROL3: key_code = 42949674765;
pub(crate) const KEYC_SECONDCLICK7_CONTROL4: key_code = 42949674766;
pub(crate) const KEYC_SECONDCLICK7_CONTROL5: key_code = 42949674767;
pub(crate) const KEYC_SECONDCLICK7_CONTROL6: key_code = 42949674768;
pub(crate) const KEYC_SECONDCLICK7_CONTROL7: key_code = 42949674769;
pub(crate) const KEYC_SECONDCLICK7_CONTROL8: key_code = 42949674770;
pub(crate) const KEYC_SECONDCLICK7_CONTROL9: key_code = 42949674771;
pub(crate) const KEYC_SECONDCLICK7_EMPTY: key_code = 42949674761;
pub(crate) const KEYC_SECONDCLICK7_PANE: key_code = 42949674752;
pub(crate) const KEYC_SECONDCLICK7_SCROLLBAR_DOWN: key_code = 42949674760;
pub(crate) const KEYC_SECONDCLICK7_SCROLLBAR_SLIDER: key_code = 42949674759;
pub(crate) const KEYC_SECONDCLICK7_SCROLLBAR_UP: key_code = 42949674758;
pub(crate) const KEYC_SECONDCLICK7_STATUS: key_code = 42949674753;
pub(crate) const KEYC_SECONDCLICK7_STATUS_DEFAULT: key_code = 42949674756;
pub(crate) const KEYC_SECONDCLICK7_STATUS_LEFT: key_code = 42949674754;
pub(crate) const KEYC_SECONDCLICK7_STATUS_RIGHT: key_code = 42949674755;
pub(crate) const KEYC_SECONDCLICK8_BORDER: key_code = 42949675013;
pub(crate) const KEYC_SECONDCLICK8_CONTROL0: key_code = 42949675018;
pub(crate) const KEYC_SECONDCLICK8_CONTROL1: key_code = 42949675019;
pub(crate) const KEYC_SECONDCLICK8_CONTROL2: key_code = 42949675020;
pub(crate) const KEYC_SECONDCLICK8_CONTROL3: key_code = 42949675021;
pub(crate) const KEYC_SECONDCLICK8_CONTROL4: key_code = 42949675022;
pub(crate) const KEYC_SECONDCLICK8_CONTROL5: key_code = 42949675023;
pub(crate) const KEYC_SECONDCLICK8_CONTROL6: key_code = 42949675024;
pub(crate) const KEYC_SECONDCLICK8_CONTROL7: key_code = 42949675025;
pub(crate) const KEYC_SECONDCLICK8_CONTROL8: key_code = 42949675026;
pub(crate) const KEYC_SECONDCLICK8_CONTROL9: key_code = 42949675027;
pub(crate) const KEYC_SECONDCLICK8_EMPTY: key_code = 42949675017;
pub(crate) const KEYC_SECONDCLICK8_PANE: key_code = 42949675008;
pub(crate) const KEYC_SECONDCLICK8_SCROLLBAR_DOWN: key_code = 42949675016;
pub(crate) const KEYC_SECONDCLICK8_SCROLLBAR_SLIDER: key_code = 42949675015;
pub(crate) const KEYC_SECONDCLICK8_SCROLLBAR_UP: key_code = 42949675014;
pub(crate) const KEYC_SECONDCLICK8_STATUS: key_code = 42949675009;
pub(crate) const KEYC_SECONDCLICK8_STATUS_DEFAULT: key_code = 42949675012;
pub(crate) const KEYC_SECONDCLICK8_STATUS_LEFT: key_code = 42949675010;
pub(crate) const KEYC_SECONDCLICK8_STATUS_RIGHT: key_code = 42949675011;
pub(crate) const KEYC_SECONDCLICK9_BORDER: key_code = 42949675269;
pub(crate) const KEYC_SECONDCLICK9_CONTROL0: key_code = 42949675274;
pub(crate) const KEYC_SECONDCLICK9_CONTROL1: key_code = 42949675275;
pub(crate) const KEYC_SECONDCLICK9_CONTROL2: key_code = 42949675276;
pub(crate) const KEYC_SECONDCLICK9_CONTROL3: key_code = 42949675277;
pub(crate) const KEYC_SECONDCLICK9_CONTROL4: key_code = 42949675278;
pub(crate) const KEYC_SECONDCLICK9_CONTROL5: key_code = 42949675279;
pub(crate) const KEYC_SECONDCLICK9_CONTROL6: key_code = 42949675280;
pub(crate) const KEYC_SECONDCLICK9_CONTROL7: key_code = 42949675281;
pub(crate) const KEYC_SECONDCLICK9_CONTROL8: key_code = 42949675282;
pub(crate) const KEYC_SECONDCLICK9_CONTROL9: key_code = 42949675283;
pub(crate) const KEYC_SECONDCLICK9_EMPTY: key_code = 42949675273;
pub(crate) const KEYC_SECONDCLICK9_PANE: key_code = 42949675264;
pub(crate) const KEYC_SECONDCLICK9_SCROLLBAR_DOWN: key_code = 42949675272;
pub(crate) const KEYC_SECONDCLICK9_SCROLLBAR_SLIDER: key_code = 42949675271;
pub(crate) const KEYC_SECONDCLICK9_SCROLLBAR_UP: key_code = 42949675270;
pub(crate) const KEYC_SECONDCLICK9_STATUS: key_code = 42949675265;
pub(crate) const KEYC_SECONDCLICK9_STATUS_DEFAULT: key_code = 42949675268;
pub(crate) const KEYC_SECONDCLICK9_STATUS_LEFT: key_code = 42949675266;
pub(crate) const KEYC_SECONDCLICK9_STATUS_RIGHT: key_code = 42949675267;
pub const KEYC_SENT: key_code = 18014398509481984;
pub(crate) const KEYC_SHIFT: key_code = 70368744177664;
pub(crate) const KEYC_TRIPLECLICK10_BORDER: key_code = 51539610117;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL0: key_code = 51539610122;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL1: key_code = 51539610123;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL2: key_code = 51539610124;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL3: key_code = 51539610125;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL4: key_code = 51539610126;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL5: key_code = 51539610127;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL6: key_code = 51539610128;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL7: key_code = 51539610129;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL8: key_code = 51539610130;
pub(crate) const KEYC_TRIPLECLICK10_CONTROL9: key_code = 51539610131;
pub(crate) const KEYC_TRIPLECLICK10_EMPTY: key_code = 51539610121;
pub(crate) const KEYC_TRIPLECLICK10_PANE: key_code = 51539610112;
pub(crate) const KEYC_TRIPLECLICK10_SCROLLBAR_DOWN: key_code = 51539610120;
pub(crate) const KEYC_TRIPLECLICK10_SCROLLBAR_SLIDER: key_code = 51539610119;
pub(crate) const KEYC_TRIPLECLICK10_SCROLLBAR_UP: key_code = 51539610118;
pub(crate) const KEYC_TRIPLECLICK10_STATUS: key_code = 51539610113;
pub(crate) const KEYC_TRIPLECLICK10_STATUS_DEFAULT: key_code = 51539610116;
pub(crate) const KEYC_TRIPLECLICK10_STATUS_LEFT: key_code = 51539610114;
pub(crate) const KEYC_TRIPLECLICK10_STATUS_RIGHT: key_code = 51539610115;
pub(crate) const KEYC_TRIPLECLICK11_BORDER: key_code = 51539610373;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL0: key_code = 51539610378;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL1: key_code = 51539610379;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL2: key_code = 51539610380;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL3: key_code = 51539610381;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL4: key_code = 51539610382;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL5: key_code = 51539610383;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL6: key_code = 51539610384;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL7: key_code = 51539610385;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL8: key_code = 51539610386;
pub(crate) const KEYC_TRIPLECLICK11_CONTROL9: key_code = 51539610387;
pub(crate) const KEYC_TRIPLECLICK11_EMPTY: key_code = 51539610377;
pub(crate) const KEYC_TRIPLECLICK11_PANE: key_code = 51539610368;
pub(crate) const KEYC_TRIPLECLICK11_SCROLLBAR_DOWN: key_code = 51539610376;
pub(crate) const KEYC_TRIPLECLICK11_SCROLLBAR_SLIDER: key_code = 51539610375;
pub(crate) const KEYC_TRIPLECLICK11_SCROLLBAR_UP: key_code = 51539610374;
pub(crate) const KEYC_TRIPLECLICK11_STATUS: key_code = 51539610369;
pub(crate) const KEYC_TRIPLECLICK11_STATUS_DEFAULT: key_code = 51539610372;
pub(crate) const KEYC_TRIPLECLICK11_STATUS_LEFT: key_code = 51539610370;
pub(crate) const KEYC_TRIPLECLICK11_STATUS_RIGHT: key_code = 51539610371;
pub(crate) const KEYC_TRIPLECLICK1_BORDER: key_code = 51539607813;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL0: key_code = 51539607818;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL1: key_code = 51539607819;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL2: key_code = 51539607820;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL3: key_code = 51539607821;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL4: key_code = 51539607822;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL5: key_code = 51539607823;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL6: key_code = 51539607824;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL7: key_code = 51539607825;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL8: key_code = 51539607826;
pub(crate) const KEYC_TRIPLECLICK1_CONTROL9: key_code = 51539607827;
pub(crate) const KEYC_TRIPLECLICK1_EMPTY: key_code = 51539607817;
pub(crate) const KEYC_TRIPLECLICK1_PANE: key_code = 51539607808;
pub(crate) const KEYC_TRIPLECLICK1_SCROLLBAR_DOWN: key_code = 51539607816;
pub(crate) const KEYC_TRIPLECLICK1_SCROLLBAR_SLIDER: key_code = 51539607815;
pub(crate) const KEYC_TRIPLECLICK1_SCROLLBAR_UP: key_code = 51539607814;
pub(crate) const KEYC_TRIPLECLICK1_STATUS: key_code = 51539607809;
pub(crate) const KEYC_TRIPLECLICK1_STATUS_DEFAULT: key_code = 51539607812;
pub(crate) const KEYC_TRIPLECLICK1_STATUS_LEFT: key_code = 51539607810;
pub(crate) const KEYC_TRIPLECLICK1_STATUS_RIGHT: key_code = 51539607811;
pub(crate) const KEYC_TRIPLECLICK2_BORDER: key_code = 51539608069;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL0: key_code = 51539608074;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL1: key_code = 51539608075;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL2: key_code = 51539608076;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL3: key_code = 51539608077;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL4: key_code = 51539608078;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL5: key_code = 51539608079;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL6: key_code = 51539608080;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL7: key_code = 51539608081;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL8: key_code = 51539608082;
pub(crate) const KEYC_TRIPLECLICK2_CONTROL9: key_code = 51539608083;
pub(crate) const KEYC_TRIPLECLICK2_EMPTY: key_code = 51539608073;
pub(crate) const KEYC_TRIPLECLICK2_PANE: key_code = 51539608064;
pub(crate) const KEYC_TRIPLECLICK2_SCROLLBAR_DOWN: key_code = 51539608072;
pub(crate) const KEYC_TRIPLECLICK2_SCROLLBAR_SLIDER: key_code = 51539608071;
pub(crate) const KEYC_TRIPLECLICK2_SCROLLBAR_UP: key_code = 51539608070;
pub(crate) const KEYC_TRIPLECLICK2_STATUS: key_code = 51539608065;
pub(crate) const KEYC_TRIPLECLICK2_STATUS_DEFAULT: key_code = 51539608068;
pub(crate) const KEYC_TRIPLECLICK2_STATUS_LEFT: key_code = 51539608066;
pub(crate) const KEYC_TRIPLECLICK2_STATUS_RIGHT: key_code = 51539608067;
pub(crate) const KEYC_TRIPLECLICK3_BORDER: key_code = 51539608325;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL0: key_code = 51539608330;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL1: key_code = 51539608331;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL2: key_code = 51539608332;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL3: key_code = 51539608333;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL4: key_code = 51539608334;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL5: key_code = 51539608335;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL6: key_code = 51539608336;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL7: key_code = 51539608337;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL8: key_code = 51539608338;
pub(crate) const KEYC_TRIPLECLICK3_CONTROL9: key_code = 51539608339;
pub(crate) const KEYC_TRIPLECLICK3_EMPTY: key_code = 51539608329;
pub(crate) const KEYC_TRIPLECLICK3_PANE: key_code = 51539608320;
pub(crate) const KEYC_TRIPLECLICK3_SCROLLBAR_DOWN: key_code = 51539608328;
pub(crate) const KEYC_TRIPLECLICK3_SCROLLBAR_SLIDER: key_code = 51539608327;
pub(crate) const KEYC_TRIPLECLICK3_SCROLLBAR_UP: key_code = 51539608326;
pub(crate) const KEYC_TRIPLECLICK3_STATUS: key_code = 51539608321;
pub(crate) const KEYC_TRIPLECLICK3_STATUS_DEFAULT: key_code = 51539608324;
pub(crate) const KEYC_TRIPLECLICK3_STATUS_LEFT: key_code = 51539608322;
pub(crate) const KEYC_TRIPLECLICK3_STATUS_RIGHT: key_code = 51539608323;
pub(crate) const KEYC_TRIPLECLICK6_BORDER: key_code = 51539609093;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL0: key_code = 51539609098;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL1: key_code = 51539609099;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL2: key_code = 51539609100;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL3: key_code = 51539609101;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL4: key_code = 51539609102;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL5: key_code = 51539609103;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL6: key_code = 51539609104;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL7: key_code = 51539609105;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL8: key_code = 51539609106;
pub(crate) const KEYC_TRIPLECLICK6_CONTROL9: key_code = 51539609107;
pub(crate) const KEYC_TRIPLECLICK6_EMPTY: key_code = 51539609097;
pub(crate) const KEYC_TRIPLECLICK6_PANE: key_code = 51539609088;
pub(crate) const KEYC_TRIPLECLICK6_SCROLLBAR_DOWN: key_code = 51539609096;
pub(crate) const KEYC_TRIPLECLICK6_SCROLLBAR_SLIDER: key_code = 51539609095;
pub(crate) const KEYC_TRIPLECLICK6_SCROLLBAR_UP: key_code = 51539609094;
pub(crate) const KEYC_TRIPLECLICK6_STATUS: key_code = 51539609089;
pub(crate) const KEYC_TRIPLECLICK6_STATUS_DEFAULT: key_code = 51539609092;
pub(crate) const KEYC_TRIPLECLICK6_STATUS_LEFT: key_code = 51539609090;
pub(crate) const KEYC_TRIPLECLICK6_STATUS_RIGHT: key_code = 51539609091;
pub(crate) const KEYC_TRIPLECLICK7_BORDER: key_code = 51539609349;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL0: key_code = 51539609354;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL1: key_code = 51539609355;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL2: key_code = 51539609356;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL3: key_code = 51539609357;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL4: key_code = 51539609358;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL5: key_code = 51539609359;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL6: key_code = 51539609360;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL7: key_code = 51539609361;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL8: key_code = 51539609362;
pub(crate) const KEYC_TRIPLECLICK7_CONTROL9: key_code = 51539609363;
pub(crate) const KEYC_TRIPLECLICK7_EMPTY: key_code = 51539609353;
pub(crate) const KEYC_TRIPLECLICK7_PANE: key_code = 51539609344;
pub(crate) const KEYC_TRIPLECLICK7_SCROLLBAR_DOWN: key_code = 51539609352;
pub(crate) const KEYC_TRIPLECLICK7_SCROLLBAR_SLIDER: key_code = 51539609351;
pub(crate) const KEYC_TRIPLECLICK7_SCROLLBAR_UP: key_code = 51539609350;
pub(crate) const KEYC_TRIPLECLICK7_STATUS: key_code = 51539609345;
pub(crate) const KEYC_TRIPLECLICK7_STATUS_DEFAULT: key_code = 51539609348;
pub(crate) const KEYC_TRIPLECLICK7_STATUS_LEFT: key_code = 51539609346;
pub(crate) const KEYC_TRIPLECLICK7_STATUS_RIGHT: key_code = 51539609347;
pub(crate) const KEYC_TRIPLECLICK8_BORDER: key_code = 51539609605;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL0: key_code = 51539609610;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL1: key_code = 51539609611;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL2: key_code = 51539609612;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL3: key_code = 51539609613;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL4: key_code = 51539609614;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL5: key_code = 51539609615;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL6: key_code = 51539609616;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL7: key_code = 51539609617;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL8: key_code = 51539609618;
pub(crate) const KEYC_TRIPLECLICK8_CONTROL9: key_code = 51539609619;
pub(crate) const KEYC_TRIPLECLICK8_EMPTY: key_code = 51539609609;
pub(crate) const KEYC_TRIPLECLICK8_PANE: key_code = 51539609600;
pub(crate) const KEYC_TRIPLECLICK8_SCROLLBAR_DOWN: key_code = 51539609608;
pub(crate) const KEYC_TRIPLECLICK8_SCROLLBAR_SLIDER: key_code = 51539609607;
pub(crate) const KEYC_TRIPLECLICK8_SCROLLBAR_UP: key_code = 51539609606;
pub(crate) const KEYC_TRIPLECLICK8_STATUS: key_code = 51539609601;
pub(crate) const KEYC_TRIPLECLICK8_STATUS_DEFAULT: key_code = 51539609604;
pub(crate) const KEYC_TRIPLECLICK8_STATUS_LEFT: key_code = 51539609602;
pub(crate) const KEYC_TRIPLECLICK8_STATUS_RIGHT: key_code = 51539609603;
pub(crate) const KEYC_TRIPLECLICK9_BORDER: key_code = 51539609861;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL0: key_code = 51539609866;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL1: key_code = 51539609867;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL2: key_code = 51539609868;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL3: key_code = 51539609869;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL4: key_code = 51539609870;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL5: key_code = 51539609871;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL6: key_code = 51539609872;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL7: key_code = 51539609873;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL8: key_code = 51539609874;
pub(crate) const KEYC_TRIPLECLICK9_CONTROL9: key_code = 51539609875;
pub(crate) const KEYC_TRIPLECLICK9_EMPTY: key_code = 51539609865;
pub(crate) const KEYC_TRIPLECLICK9_PANE: key_code = 51539609856;
pub(crate) const KEYC_TRIPLECLICK9_SCROLLBAR_DOWN: key_code = 51539609864;
pub(crate) const KEYC_TRIPLECLICK9_SCROLLBAR_SLIDER: key_code = 51539609863;
pub(crate) const KEYC_TRIPLECLICK9_SCROLLBAR_UP: key_code = 51539609862;
pub(crate) const KEYC_TRIPLECLICK9_STATUS: key_code = 51539609857;
pub(crate) const KEYC_TRIPLECLICK9_STATUS_DEFAULT: key_code = 51539609860;
pub(crate) const KEYC_TRIPLECLICK9_STATUS_LEFT: key_code = 51539609858;
pub(crate) const KEYC_TRIPLECLICK9_STATUS_RIGHT: key_code = 51539609859;
pub const KEYC_UNKNOWN: key_code = 8589934593;
pub(crate) const KEYC_UP: key_code = 8589934619;
pub(crate) const KEYC_USER: key_code = 4294967296;
pub(crate) const KEYC_VI: key_code = 9007199254740992;

pub const fn keyc_is_mouse(key: key_code) -> bool {
    let key_type = key & KEYC_MASK_TYPE;
    key_type >= (KEYC_TYPE_MOUSEMOVE as key_code) << 32
        && key_type <= (KEYC_TYPE_WHEELRIGHT as key_code) << 32
}

pub(crate) const fn keyc_is_wheel(key_type: key_code_type) -> bool {
    key_type == KEYC_TYPE_WHEELUP
        || key_type == KEYC_TYPE_WHEELDOWN
        || key_type == KEYC_TYPE_WHEELLEFT
        || key_type == KEYC_TYPE_WHEELRIGHT
}

pub const KEY_BINDING_REPEAT: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;

pub const MODEKEY_EMACS: ::core::ffi::c_int = 0 as ::core::ffi::c_int;

pub const MODEKEY_VI: ::core::ffi::c_int = 1 as ::core::ffi::c_int;

#[repr(C)]
pub struct key_event {
    /// Explicit dispatch target, observed without extending its lifetime.
    /// An empty handle uses the queue client; an expired explicit target must not fall back.
    pub client: ClientWeak,
    pub key: key_code,
    pub m: mouse_event,
    pub bytes: Option<Vec<u8>>,
}

impl key_event {
    pub fn new(key: key_code, m: mouse_event, bytes: Option<Vec<u8>>) -> Box<Self> {
        Box::new(Self {
            client: std::rc::Weak::new(),
            key,
            m,
            bytes,
        })
    }

    /// Retain the explicit client, or resolve the queue client only when no
    /// explicit target was supplied. Expiry must not redirect input.
    pub fn resolve_client(
        &self,
        fallback: impl FnOnce() -> Option<ClientRef>,
    ) -> Option<ClientRef> {
        if std::rc::Weak::ptr_eq(&self.client, &std::rc::Weak::new()) {
            fallback()
        } else {
            self.client.upgrade()
        }
    }

    pub fn metadata_snapshot(&self) -> Self {
        Self {
            client: self.client.clone(),
            key: self.key,
            m: self.m,
            bytes: None,
        }
    }

    pub fn bytes_ptr_len(&self) -> Option<&[u8]> {
        self.bytes.as_deref()
    }
}

#[repr(C)]
pub struct key_table {
    /// Stable numeric identity for mode-tree sections; never an address.
    pub(crate) identity: u64,
    pub name: std::ffi::CString,
    pub activity_time: SystemTime,
    pub key_bindings: key_bindings,
    pub default_key_bindings: key_bindings,
}

impl key_table {
    pub fn empty() -> Self {
        thread_local! { static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
        let identity = NEXT.with(|next| {
            let id = next.get();
            assert!(id < (1_u64 << 62), "key table identity exhausted");
            next.set(id + 1);
            id
        });
        Self {
            identity,
            name: Default::default(),
            activity_time: UNIX_EPOCH,
            key_bindings: key_bindings::default(),
            default_key_bindings: key_bindings::default(),
        }
    }
}

/// Each table owns its map directly; bindings keep their stable allocations.
#[derive(Default)]
pub struct key_bindings {
    pub storage: std::collections::BTreeMap<key_code, Box<key_binding>>,
}

impl key_bindings {
    pub fn get(&self, key: key_code) -> Option<&key_binding> {
        self.storage.get(&key).map(Box::as_ref)
    }

    pub fn get_mut(&mut self, key: key_code) -> Option<&mut key_binding> {
        self.storage.get_mut(&key).map(Box::as_mut)
    }

    pub fn iter(&self) -> impl Iterator<Item = &key_binding> {
        self.storage.values().map(Box::as_ref)
    }

    pub fn insert(&mut self, binding: Box<key_binding>) {
        self.storage.insert(binding.key, binding);
    }

    pub fn remove(&mut self, key: key_code) -> Option<Box<key_binding>> {
        self.storage.remove(&key)
    }
}

pub struct key_binding {
    pub key: key_code,
    pub commands: crate::actions::ProgramRef,
    pub note: Option<std::ffi::CString>,
    pub tablename: Option<std::ffi::CString>,
    pub flags: ::core::ffi::c_int,
}

impl key_binding {
    /// Borrow the retained command list for the remaining legacy command APIs.
    pub fn cmdlist(&self) -> &crate::actions::ProgramRef {
        &self.commands
    }

    /// Release the binding borrow before queueing or calling code that can
    /// replace the binding or remove its table.
    pub fn command(&self) -> KeyBindingCommand {
        KeyBindingCommand {
            key: self.key,
            commands: std::rc::Rc::clone(&self.commands),
            flags: self.flags,
        }
    }
}

pub struct KeyBindingCommand {
    pub key: key_code,
    pub commands: crate::actions::ProgramRef,
    pub flags: ::core::ffi::c_int,
}

impl KeyBindingCommand {
    pub fn cmdlist(&self) -> &crate::actions::ProgramRef {
        &self.commands
    }
}

#[cfg(test)]
mod tests {
    use super::{
        KEYC_BUILD_MODIFIERS, KEYC_F1, KEYC_MASK_MODIFIERS, KEYC_META, KEYC_MOUSE_LOCATION_NOWHERE,
        KEYC_MOUSE_LOCATION_PANE, KEYC_NUSER, KEYC_TYPE_NOTYPE, KEYC_TYPE_UNICODE, key_code,
        key_code_mouse_location, key_code_type,
    };
    use ::core::mem::{align_of, size_of};

    #[test]
    fn key_domains_match_translated_c_baseline() {
        assert_eq!(size_of::<key_code>(), 8);
        assert_eq!(align_of::<key_code>(), 8);
        assert_eq!(size_of::<key_code_type>(), 4);
        assert_eq!(align_of::<key_code_type>(), 4);
        assert_eq!(size_of::<key_code_mouse_location>(), 4);
        assert_eq!(align_of::<key_code_mouse_location>(), 4);
        assert_eq!(KEYC_TYPE_UNICODE, 0);
        assert_eq!(KEYC_TYPE_NOTYPE, 15);
        assert_eq!(KEYC_F1, 8589934600);
        assert_eq!(KEYC_META, 0x100000000000);
        assert_eq!(KEYC_MASK_MODIFIERS, 0xff0000000000);
        assert_eq!(KEYC_BUILD_MODIFIERS, 0x10000000000000);
        assert_eq!(KEYC_NUSER, 1000);
        assert_eq!(KEYC_MOUSE_LOCATION_PANE, 0);
        assert_eq!(KEYC_MOUSE_LOCATION_NOWHERE, 20);
    }
}
