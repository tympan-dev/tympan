//! How far two colours stand apart, by WCAG 2 and APCA-W3 (0.0.98G-4g): in exact integers and
//! lookup tables, so that every stage that asks gets the same answer on every target.

use crate::kit::Rgb8;

/// Each value of an sRGB channel made linear, in hundred thousandths.
pub(crate) const LINEAR: [u32; 256] = [
    0, 30, 61, 91, 121, 152, 182, 212, 243, 273, 304, 335, 368, 402, 439, 478, 518, 561, 605, 651,
    700, 750, 802, 857, 913, 972, 1033, 1096, 1161, 1229, 1298, 1370, 1444, 1521, 1600, 1681, 1764,
    1850, 1938, 2029, 2122, 2217, 2315, 2416, 2519, 2624, 2732, 2843, 2956, 3071, 3190, 3310, 3434,
    3560, 3689, 3820, 3955, 4092, 4231, 4374, 4519, 4667, 4817, 4971, 5127, 5286, 5448, 5613, 5781,
    5951, 6125, 6301, 6480, 6663, 6848, 7036, 7227, 7421, 7619, 7819, 8022, 8228, 8438, 8650, 8866,
    9084, 9306, 9531, 9759, 9990, 10224, 10462, 10702, 10946, 11193, 11444, 11697, 11954, 12214,
    12477, 12744, 13014, 13287, 13563, 13843, 14126, 14413, 14703, 14996, 15293, 15593, 15896,
    16203, 16513, 16827, 17144, 17465, 17789, 18116, 18447, 18782, 19120, 19462, 19807, 20156,
    20508, 20864, 21223, 21586, 21953, 22323, 22697, 23074, 23455, 23840, 24228, 24620, 25016,
    25415, 25818, 26225, 26636, 27050, 27468, 27889, 28315, 28744, 29177, 29614, 30054, 30499,
    30947, 31399, 31855, 32314, 32778, 33245, 33716, 34191, 34670, 35153, 35640, 36131, 36625,
    37124, 37626, 38133, 38643, 39157, 39676, 40198, 40724, 41254, 41789, 42327, 42869, 43415,
    43966, 44520, 45079, 45641, 46208, 46778, 47353, 47932, 48515, 49102, 49693, 50289, 50888,
    51492, 52100, 52712, 53328, 53948, 54572, 55201, 55834, 56471, 57112, 57758, 58408, 59062,
    59720, 60383, 61050, 61721, 62396, 63076, 63760, 64448, 65141, 65837, 66539, 67244, 67954,
    68669, 69387, 70110, 70838, 71569, 72306, 73046, 73791, 74540, 75294, 76052, 76815, 77582,
    78354, 79130, 79910, 80695, 81485, 82279, 83077, 83880, 84687, 85499, 86316, 87137, 87962,
    88792, 89627, 90466, 91310, 92158, 93011, 93869, 94731, 95597, 96469, 97345, 98225, 99110,
    100000,
];

/// 0.05 in the units of [`luminance`].
const FLARE: u64 = 50_000_000;

/// The relative luminance in thousand millionths.
fn luminance(c: Rgb8) -> u64 {
    let part = |v: u8, weight: u64| {
        let linear = LINEAR.get(usize::from(v)).copied().unwrap_or_default();
        u64::from(linear).saturating_mul(weight)
    };
    part(c.r, 2126)
        .saturating_add(part(c.g, 7152))
        .saturating_add(part(c.b, 722))
}

/// The contrast ratio of two colours in hundredths, rounded down.
#[must_use]
pub fn ratio(a: Rgb8, b: Rgb8) -> u64 {
    let (a, b) = (luminance(a), luminance(b));
    let (light, dark) = (a.max(b), a.min(b));
    let light = light.saturating_add(FLARE).saturating_mul(100);
    light
        .checked_div(dark.saturating_add(FLARE))
        .unwrap_or_default()
}

/// Minimum APCA `|L^c|` (in tenths) for non-text marks such as borders and routes.
pub const APCA_NON_TEXT: u32 = 300;
/// Minimum APCA `|L^c|` (in tenths) for body/label text and dark solid fills.
pub const APCA_BODY: u32 = 600;
/// Minimum APCA `|L^c|` (in tenths) for large bold headings.
pub const APCA_HEADING: u32 = 450;

/// Picks `paper` or `ink`, whichever has higher APCA `|L^c|` contrast against `bg` (ties pick
/// `paper`). Light themes naturally select `paper` (white) on deep light solids; dark themes with
/// Variant B deep chromatic solids naturally select `ink` (crisp light text).
#[must_use]
pub fn solid_ink(paper: Rgb8, ink: Rgb8, bg: Rgb8) -> Rgb8 {
    if apca_lc(ink, bg).unsigned_abs() > apca_lc(paper, bg).unsigned_abs() {
        ink
    } else {
        paper
    }
}

/// Fixed-point unit for APCA luminance and power tables (`10^9`).
const APCA_SCALE: u64 = 1_000_000_000;
/// Soft-clamp black threshold (`0.022` in [`APCA_SCALE`] units).
const APCA_BLK_THRS: u64 = 22_000_000;
/// Minimum luminance difference (`0.0005` in [`APCA_SCALE`] units).
const APCA_DELTA_Y_MIN: u64 = 500_000;
/// Low-contrast clip threshold (`0.1` in [`APCA_SCALE`] units).
const APCA_LO_CLIP: u64 = 100_000_000;
/// Low-contrast offset (`0.027` in [`APCA_SCALE`] units).
const APCA_LO_OFFSET: u64 = 27_000_000;
/// Number of intervals in [`APCA_CLAMP`].
const APCA_CLAMP_STEPS: u64 = 64;
/// Number of intervals in each `APCA_POW_*` table.
const APCA_POW_STEPS: u64 = 128;

/// `(v / 255)^2.4 * 10^9` (APCA-W3 0.0.98G-4g `mainTRC`), rounded to the nearest integer.
const APCA_TRC: [u32; 256] = [
    0, 1676, 8847, 23410, 46693, 79769, 123557, 178871, 246445, 326953, 421021, 529232, 652137,
    790256, 944084, 1114096, 1300743, 1504461, 1725669, 1964772, 2222161, 2498215, 2793303,
    3107781, 3441997, 3796292, 4170994, 4566428, 4982908, 5420742, 5880234, 6361677, 6865363,
    7391576, 7940594, 8512691, 9108137, 9727197, 10370130, 11037193, 11728637, 12444711, 13185660,
    13951723, 14743140, 15560144, 16402965, 17271833, 18166972, 19088604, 20036948, 21012222,
    22014640, 23044413, 24101751, 25186860, 26299944, 27441208, 28610849, 29809068, 31036059,
    32292017, 33577134, 34891600, 36235604, 37609332, 39012970, 40446700, 41910704, 43405162,
    44930253, 46486153, 48073037, 49691079, 51340453, 53021328, 54733874, 56478260, 58254652,
    60063217, 61904117, 63777518, 65683580, 67622464, 69594329, 71599335, 73637638, 75709395,
    77814760, 79953887, 82126930, 84334041, 86575369, 88851066, 91161280, 93506159, 95885851,
    98300501, 100750254, 103235255, 105755647, 108311573, 110903175, 113530593, 116193968,
    118893438, 121629142, 124401218, 127209803, 130055033, 132937042, 135855966, 138811939,
    141805094, 144835562, 147903477, 151008969, 154152167, 157333203, 160552205, 163809301,
    167104619, 170438287, 173810430, 177221175, 180670646, 184158969, 187686267, 191252664,
    194858283, 198503246, 202187674, 205911689, 209675412, 213478962, 217322459, 221206023,
    225129770, 229093820, 233098290, 237143296, 241228956, 245355385, 249522698, 253731010,
    257980436, 262271090, 266603085, 270976534, 275391550, 279848246, 284346731, 288887119,
    293469519, 298094043, 302760799, 307469897, 312221447, 317015557, 321852336, 326731890,
    331654328, 336619757, 341628282, 346680011, 351775050, 356913503, 362095475, 367321072,
    372590398, 377903556, 383260650, 388661784, 394107060, 399596580, 405130448, 410708763,
    416331629, 421999146, 427711415, 433468536, 439270609, 445117735, 451010011, 456947538,
    462930415, 468958739, 475032608, 481152122, 487317376, 493528468, 499785496, 506088555,
    512437742, 518833152, 525274882, 531763027, 538297682, 544878941, 551506900, 558181652,
    564903291, 571671911, 578487605, 585350466, 592260588, 599218062, 606222981, 613275437,
    620375522, 627523327, 634718943, 641962461, 649253972, 656593566, 663981334, 671417366,
    678901750, 686434577, 694015936, 701645915, 709324603, 717052089, 724828462, 732653808,
    740528215, 748451772, 756424565, 764446682, 772518208, 780639232, 788809838, 797030114,
    805300145, 813620017, 821989815, 830409625, 838879531, 847399618, 855969971, 864590675,
    873261813, 881983469, 890755728, 899578672, 908452385, 917376950, 926352451, 935378969,
    944456587, 953585388, 962765454, 971996866, 981279707, 990614058, 1000000000,
];

/// `(0.022 * i / 64)^1.414 * 10^9`, for APCA black soft-clamping (`blkClmp = 1.414`).
const APCA_CLAMP: [u32; 65] = [
    0, 12655, 33721, 59827, 89859, 123194, 159424, 198251, 239451, 282843, 328282, 375644, 424824,
    475733, 528290, 582425, 638077, 695188, 753707, 813588, 874790, 937271, 1000997, 1065934,
    1132051, 1199318, 1267709, 1337197, 1407760, 1479374, 1552018, 1625671, 1700314, 1775930,
    1852501, 1930009, 2008440, 2087779, 2168010, 2249120, 2331095, 2413924, 2497593, 2582091,
    2667407, 2753529, 2840447, 2928152, 3016632, 3105878, 3195882, 3286635, 3378127, 3470350,
    3563297, 3656958, 3751328, 3846398, 3942161, 4038610, 4135738, 4233539, 4332006, 4431132,
    4530912,
];

/// `(i / 128)^1.12 * 10^9`: indexed by `sqrt(Y)` to evaluate `Y^0.56` (`normBG`).
const APCA_POW_056: [u32; 129] = [
    0, 4364403, 9485898, 14938282, 20617311, 26471054, 32467903, 38586433, 44811102, 51130077,
    57534035, 64015426, 70568003, 77186507, 83866445, 90603932, 97395572, 104238373, 111129674,
    118067092, 125048483, 132071906, 139135591, 146237923, 153377419, 160552711, 167762536,
    175005722, 182281179, 189587889, 196924903, 204291328, 211686328, 219109116, 226558949,
    234035125, 241536982, 249063889, 256615250, 264190498, 271789093, 279410520, 287054288,
    294719929, 302406994, 310115054, 317843698, 325592532, 333361176, 341149268, 348956457,
    356782407, 364626794, 372489305, 380369640, 388267506, 396182624, 404114722, 412063538,
    420028817, 428010314, 436007790, 444021016, 452049767, 460093825, 468152981, 476227030,
    484315773, 492419016, 500536573, 508668259, 516813899, 524973317, 533146346, 541332822,
    549532585, 557745477, 565971348, 574210050, 582461436, 590725365, 599001700, 607290306,
    615591051, 623903805, 632228444, 640564844, 648912884, 657272447, 665643417, 674025682,
    682419131, 690823656, 699239150, 707665511, 716102635, 724550424, 733008780, 741477605,
    749956808, 758446295, 766945975, 775455760, 783975563, 792505298, 801044880, 809594228,
    818153260, 826721896, 835300058, 843887670, 852484655, 861090939, 869706450, 878331114,
    886964862, 895607624, 904259331, 912919917, 921589315, 930267459, 938954286, 947649732,
    956353736, 965066236, 973787171, 982516482, 991254111, 1000000000,
];

/// `(i / 128)^1.14 * 10^9`: indexed by `sqrt(Y)` to evaluate `Y^0.57` (`normTXT`).
const APCA_POW_057: [u32; 129] = [
    0, 3960779, 8728806, 13857946, 19236631, 24808839, 30540283, 36407629, 42393885, 48486082,
    54673973, 60949240, 67304989, 73735403, 80235506, 86800988, 93428078, 100113445, 106854125,
    113647462, 120491061, 127382753, 134320559, 141302670, 148327423, 155393284, 162498835,
    169642758, 176823829, 184040902, 191292906, 198578838, 205897754, 213248766, 220631034,
    228043766, 235486213, 242957662, 250457439, 257984900, 265539434, 273120458, 280727414,
    288359772, 296017022, 303698677, 311404270, 319133351, 326885491, 334660277, 342457309,
    350276205, 358116595, 365978123, 373860447, 381763234, 389686163, 397628926, 405591222,
    413572762, 421573264, 429592456, 437630076, 445685865, 453759578, 461850971, 469959812,
    478085872, 486228930, 494388771, 502565186, 510757970, 518966926, 527191859, 535432582,
    543688910, 551960666, 560247673, 568549761, 576866765, 585198521, 593544871, 601905659,
    610280734, 618669948, 627073156, 635490217, 643920991, 652365343, 660823140, 669294252,
    677778552, 686275915, 694786219, 703309345, 711845173, 720393591, 728954484, 737527742,
    746113257, 754710921, 763320631, 771942284, 780575778, 789221016, 797877899, 806546333,
    815226223, 823917478, 832620007, 841333720, 850058531, 858794354, 867541103, 876298695,
    885067050, 893846085, 902635722, 911435884, 920246492, 929067472, 937898749, 946740251,
    955591904, 964453638, 973325383, 982207070, 991098632, 1000000000,
];

/// `(i / 128)^1.24 * 10^9`: indexed by `sqrt(Y)` to evaluate `Y^0.62` (`revTXT`).
const APCA_POW_062: [u32; 129] = [
    0, 2438146, 5758864, 9521163, 13602353, 17938348, 22488847, 27225835, 32128557, 37180939,
    42370115, 47685525, 53118326, 58660991, 64307023, 70050752, 75887180, 81811866, 87820831,
    93910489, 100077589, 106319166, 112632510, 119015124, 125464707, 131979126, 138556399,
    145194680, 151892243, 158647472, 165458847, 172324941, 179244406, 186215970, 193238428,
    200310637, 207431515, 214600029, 221815197, 229076084, 236381795, 243731477, 251124311,
    258559514, 266036335, 273554054, 281111977, 288709438, 296345797, 304020436, 311732759,
    319482192, 327268182, 335090192, 342947704, 350840218, 358767250, 366728328, 374722999,
    382750822, 390811368, 398904222, 407028981, 415185253, 423372656, 431590821, 439839387,
    448118004, 456426330, 464764031, 473130785, 481526275, 489950193, 498402238, 506882118,
    515389545, 523924240, 532485930, 541074348, 549689234, 558330331, 566997392, 575690171,
    584408430, 593151936, 601920460, 610713777, 619531668, 628373919, 637240318, 646130660,
    655044741, 663982363, 672943331, 681927455, 690934547, 699964423, 709016902, 718091807,
    727188963, 736308201, 745449351, 754612249, 763796733, 773002642, 782229821, 791478115,
    800747372, 810037444, 819348183, 828679446, 838031091, 847402978, 856794969, 866206929,
    875638724, 885090225, 894561300, 904051824, 913561670, 923090715, 932638838, 942205918,
    951791837, 961396479, 971019729, 980661473, 990321600, 1000000000,
];

/// `(i / 128)^1.30 * 10^9`: indexed by `sqrt(Y)` to evaluate `Y^0.65` (`revBG`).
const APCA_POW_065: [u32; 129] = [
    0, 1822330, 4487103, 7601244, 11048543, 14766856, 18716458, 22869385, 27204705, 31706062,
    36360265, 41156414, 46085326, 51139137, 56311032, 61595031, 66985841, 72478740, 78069482,
    83754224, 89529474, 95392037, 101338979, 107367595, 113475382, 119660014, 125919326, 132251295,
    138654025, 145125736, 151664756, 158269504, 164938489, 171670298, 178463593, 185317101,
    192229612, 199199976, 206227091, 213309908, 220447424, 227638677, 234882747, 242178749,
    249525836, 256923191, 264370030, 271865598, 279409165, 287000031, 294637516, 302320967,
    310049750, 317823254, 325640886, 333502071, 341406256, 349352899, 357341479, 365371489,
    373442434, 381553837, 389705231, 397896165, 406126198, 414394901, 422701857, 431046659,
    439428910, 447848225, 456304227, 464796547, 473324827, 481888717, 490487874, 499121964,
    507790661, 516493645, 525230603, 534001231, 542805229, 551642304, 560512171, 569414549,
    578349163, 587315744, 596314028, 605343757, 614404677, 623496540, 632619103, 641772124,
    650955371, 660168613, 669411624, 678684181, 687986066, 697317066, 706676969, 716065570,
    725482665, 734928053, 744401540, 753902931, 763432036, 772988670, 782572647, 792183788,
    801821914, 811486850, 821178424, 830896466, 840640809, 850411288, 860207741, 870030008,
    879877932, 889751358, 899650134, 909574108, 919523133, 929497061, 939495749, 949519054,
    959566837, 969638958, 979735282, 989855674, 1000000000,
];

/// Linearly interpolates a monotonically increasing table over `[0, span]`.
fn interp_table(table: &[u32], value: u64, steps: u64, span: u64) -> u64 {
    let last = table.len().saturating_sub(1);
    if value >= span {
        return u64::from(table.get(last).copied().unwrap_or_default());
    }
    let pos = value.saturating_mul(steps);
    let idx = usize::try_from(pos.checked_div(span).unwrap_or_default())
        .unwrap_or(last)
        .min(last.saturating_sub(1));
    let rem = pos.saturating_sub(u64::try_from(idx).unwrap_or(0).saturating_mul(span));
    let lo = u64::from(table.get(idx).copied().unwrap_or_default());
    let hi = u64::from(
        table
            .get(idx.saturating_add(1))
            .copied()
            .unwrap_or_default(),
    );
    lo.saturating_add(
        hi.saturating_sub(lo)
            .saturating_mul(rem)
            .saturating_add(span >> 1)
            .checked_div(span)
            .unwrap_or_default(),
    )
}

/// APCA-W3 screen luminance `Y` in [`APCA_SCALE`] units, with black soft-clamping applied.
fn apca_y(c: Rgb8) -> u64 {
    let part = |v: u8, weight: u64| {
        let trc = APCA_TRC.get(usize::from(v)).copied().unwrap_or_default();
        u64::from(trc).saturating_mul(weight)
    };
    let raw = part(c.r, 2_126_729)
        .saturating_add(part(c.g, 7_151_522))
        .saturating_add(part(c.b, 721_750));
    let y = raw
        .saturating_add(5_000_000)
        .checked_div(10_000_000)
        .unwrap_or_default();
    if y < APCA_BLK_THRS {
        let deficit = APCA_BLK_THRS.saturating_sub(y);
        y.saturating_add(interp_table(
            &APCA_CLAMP,
            deficit,
            APCA_CLAMP_STEPS,
            APCA_BLK_THRS,
        ))
    } else {
        y
    }
}

/// Evaluates `Y^p` in [`APCA_SCALE`] units by indexing a `sqrt(Y)` table (`s^(2p)`).
fn apca_pow(y: u64, table: &[u32; 129]) -> u64 {
    let s = y.saturating_mul(APCA_SCALE).isqrt();
    interp_table(table, s, APCA_POW_STEPS, APCA_SCALE)
}

/// Perceptual contrast `L^c` of `text` over `bg` by SAPC/APCA-W3 0.0.98G-4g, in signed tenths
/// of `L^c`, truncated conservatively toward zero.
///
/// Positive values indicate normal polarity (dark text on a lighter background); negative values
/// indicate reverse polarity (light text on a darker background). Pairs below `deltaYmin` or
/// `loClip` return `0`.
#[must_use]
pub fn apca_lc(text: Rgb8, bg: Rgb8) -> i32 {
    let yt = apca_y(text);
    let yb = apca_y(bg);
    if yb.abs_diff(yt) < APCA_DELTA_Y_MIN {
        return 0;
    }
    if yb > yt {
        let diff = apca_pow(yb, &APCA_POW_056).saturating_sub(apca_pow(yt, &APCA_POW_057));
        let sapc = diff
            .saturating_mul(114)
            .checked_div(100)
            .unwrap_or_default();
        if sapc < APCA_LO_CLIP {
            return 0;
        }
        let tenths = sapc
            .saturating_sub(APCA_LO_OFFSET)
            .checked_div(1_000_000)
            .unwrap_or_default();
        i32::try_from(tenths).unwrap_or(i32::MAX)
    } else {
        let diff = apca_pow(yt, &APCA_POW_062).saturating_sub(apca_pow(yb, &APCA_POW_065));
        let sapc = diff
            .saturating_mul(114)
            .checked_div(100)
            .unwrap_or_default();
        if sapc < APCA_LO_CLIP {
            return 0;
        }
        let tenths = sapc
            .saturating_sub(APCA_LO_OFFSET)
            .checked_div(1_000_000)
            .unwrap_or_default();
        i32::try_from(tenths).unwrap_or(i32::MAX).saturating_neg()
    }
}

/// Sub-units per scene unit (CSS pixel).
const SUBUNIT: u64 = 1024;

/// Font size breakpoints (in CSS px) for [`APCA_THRESHOLD_TABLE`].
const APCA_SIZES_PX: [u64; 10] = [10, 12, 14, 16, 18, 20, 24, 36, 48, 72];

/// Minimum required `|L^c|` (in tenths) by `(size_px, weight / 100 - 1)` for weights 100..=900,
/// derived from the APCA-W3 0.0.98G-4g font lookup grid and monotonically non-increasing along
/// both axes.
const APCA_THRESHOLD_TABLE: [[u32; 9]; 10] = [
    // 100  200  300  400  500  600  700  800  900
    [900, 900, 900, 900, 900, 850, 750, 750, 750], // 10px
    [900, 900, 900, 800, 750, 700, 650, 650, 650], // 12px
    [900, 900, 850, 750, 650, 600, 600, 600, 600], // 14px
    [900, 900, 750, 700, 600, 600, 550, 550, 550], // 16px
    [900, 850, 750, 600, 600, 550, 500, 500, 500], // 18px
    [900, 800, 700, 600, 550, 500, 450, 450, 450], // 20px
    [850, 750, 600, 600, 500, 450, 450, 450, 450], // 24px
    [750, 600, 550, 450, 450, 450, 450, 450, 450], // 36px
    [650, 550, 450, 450, 450, 450, 450, 450, 450], // 48px
    [550, 450, 450, 450, 450, 450, 450, 450, 450], // 72px
];

/// Minimum required APCA `|L^c|` (in tenths) for text of `size_subunits` (`1024` per CSS pixel)
/// and CSS `weight` (`100..=900`).
///
/// Continuously bilinear-interpolated across size and weight and rounded up so no intermediate
/// size or weight underestimates required contrast.
#[must_use]
pub fn apca_threshold(size_subunits: i32, weight: u16) -> u32 {
    let min_size = APCA_SIZES_PX
        .first()
        .copied()
        .unwrap_or(10)
        .saturating_mul(SUBUNIT);
    let max_size = APCA_SIZES_PX
        .last()
        .copied()
        .unwrap_or(72)
        .saturating_mul(SUBUNIT);
    let size = u64::try_from(size_subunits)
        .unwrap_or(0)
        .clamp(min_size, max_size);

    let last_row = APCA_SIZES_PX.len().saturating_sub(1);
    let mut r0 = 0_usize;
    for (i, &px) in APCA_SIZES_PX.iter().enumerate() {
        if size >= px.saturating_mul(SUBUNIT) {
            r0 = i;
        }
    }
    let r1 = r0.saturating_add(1).min(last_row);
    let s0 = APCA_SIZES_PX
        .get(r0)
        .copied()
        .unwrap_or(10)
        .saturating_mul(SUBUNIT);
    let s1 = APCA_SIZES_PX
        .get(r1)
        .copied()
        .unwrap_or(72)
        .saturating_mul(SUBUNIT);
    let s_span = s1.saturating_sub(s0).max(1);
    let s_num = size.saturating_sub(s0);

    let w = u64::from(weight.clamp(100, 900));
    let w_off = w.saturating_sub(100);
    let c0 = usize::try_from(w_off.checked_div(100).unwrap_or(0))
        .unwrap_or(8)
        .min(8);
    let c1 = c0.saturating_add(1).min(8);
    let w_num = if c0 == c1 {
        0
    } else {
        w_off.checked_rem(100).unwrap_or(0)
    };
    let w_span = 100_u64;

    let cell = |r: usize, c: usize| -> u64 {
        u64::from(
            APCA_THRESHOLD_TABLE
                .get(r)
                .and_then(|row| row.get(c))
                .copied()
                .unwrap_or(900),
        )
    };
    let v00 = cell(r0, c0);
    let v01 = cell(r0, c1);
    let v10 = cell(r1, c0);
    let v11 = cell(r1, c1);

    let sw0 = s_span.saturating_sub(s_num);
    let sw1 = s_num;
    let ww0 = w_span.saturating_sub(w_num);
    let ww1 = w_num;

    let num = v00
        .saturating_mul(sw0)
        .saturating_mul(ww0)
        .saturating_add(v01.saturating_mul(sw0).saturating_mul(ww1))
        .saturating_add(v10.saturating_mul(sw1).saturating_mul(ww0))
        .saturating_add(v11.saturating_mul(sw1).saturating_mul(ww1));
    let den = s_span.saturating_mul(w_span);
    // Round up (outward) so required contrast is never underestimated.
    let ceil = num
        .saturating_add(den.saturating_sub(1))
        .checked_div(den)
        .unwrap_or(900);
    u32::try_from(ceil).unwrap_or(900)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8 { r, g, b }
    }

    const BLACK: Rgb8 = rgb(0, 0, 0);
    const WHITE: Rgb8 = rgb(255, 255, 255);

    #[test]
    fn apca_matches_published_098g_4g_reference_pairs() {
        // #000 on #FFF ≈ +106.04, #FFF on #000 ≈ -107.88 (truncated toward zero)
        assert_eq!(apca_lc(BLACK, WHITE), 1060);
        assert_eq!(apca_lc(WHITE, BLACK), -1078);

        // Identical and near-identical pairs clip to 0.
        assert_eq!(apca_lc(BLACK, BLACK), 0);
        assert_eq!(apca_lc(WHITE, WHITE), 0);
        assert_eq!(apca_lc(rgb(120, 120, 120), rgb(121, 121, 121)), 0);

        // Published mid-grey polarity asymmetry: #888 on #FFF (+63.06) vs #888 on #000 (-38.62).
        let mid_888 = rgb(0x88, 0x88, 0x88);
        let on_white = apca_lc(mid_888, WHITE);
        let on_black = apca_lc(mid_888, BLACK);
        assert!((629..=631).contains(&on_white), "got {on_white}");
        assert!((-387..=-385).contains(&on_black), "got {on_black}");
        assert!(on_white.unsigned_abs() > on_black.unsigned_abs() + 200);

        // #AAA on #000 (-56.24) vs #AAA on #FFF (+45.84).
        let aaa = rgb(0xAA, 0xAA, 0xAA);
        let aaa_on_black = apca_lc(aaa, BLACK);
        let aaa_on_white = apca_lc(aaa, WHITE);
        assert!((-563..=-561).contains(&aaa_on_black), "got {aaa_on_black}");
        assert!((457..=459).contains(&aaa_on_white), "got {aaa_on_white}");

        // #112233 on #DDEEFF (+91.67) and reversed (-93.07).
        let dark = rgb(0x11, 0x22, 0x33);
        let pale = rgb(0xDD, 0xEE, 0xFF);
        assert!((915..=917).contains(&apca_lc(dark, pale)));
        assert!((-931..=-929).contains(&apca_lc(pale, dark)));
    }

    #[test]
    fn apca_evaluates_island_dark_and_observatory_dark_pairs() {
        // Dark theme paper (#0E1322) and ink (#ECEEF7).
        let dark_paper = rgb(0x0E, 0x13, 0x22);
        let dark_ink = rgb(0xEC, 0xEE, 0xF7);
        let ink_on_paper = apca_lc(dark_ink, dark_paper);
        assert!(ink_on_paper <= -950, "ink on dark paper: {ink_on_paper}");

        // Variant B deep chromatic fills for island.dark stacked areas (blue, cyan, iris, orange, slate).
        let island_solids = [
            ("blue", rgb(0x00, 0x55, 0xC5)),
            ("cyan", rgb(0x00, 0x6A, 0x76)),
            ("iris", rgb(0x65, 0x2A, 0xD4)),
            ("orange", rgb(0xA1, 0x33, 0x00)),
            ("slate", rgb(0x52, 0x5D, 0x77)),
        ];
        for (name, fill) in island_solids {
            let lc = apca_lc(dark_ink, fill);
            assert!(
                lc <= -600,
                "island.dark {name} with light ink should clear L^c >= 60, got {lc}"
            );
        }

        // observatory.dark Weather mast: dark warm orange fill with light ink.
        let mast_fill = rgb(0x3B, 0x1B, 0x11);
        let mast_lc = apca_lc(dark_ink, mast_fill);
        assert!(mast_lc <= -900, "observatory.dark mast: {mast_lc}");
    }

    #[test]
    fn apca_threshold_is_continuous_and_monotone_in_size_and_weight() {
        // Key RFC anchor points.
        assert_eq!(apca_threshold(14 * 1024, 600), APCA_BODY);
        assert_eq!(apca_threshold(20 * 1024, 700), APCA_HEADING);
        assert_eq!(apca_threshold(14 * 1024, 400), 750);
        assert_eq!(apca_threshold(12 * 1024, 400), 800);

        // Monotonic non-increasing in size for every weight.
        for weight in (100_u16..=900).step_by(50) {
            let mut prev = apca_threshold(8 * 1024, weight);
            for half_px in 17..=160 {
                let cur = apca_threshold(half_px * 512, weight);
                assert!(
                    cur <= prev,
                    "weight {weight}: threshold rose from {prev} to {cur} at {half_px}/2 px"
                );
                prev = cur;
            }
        }

        // Monotonic non-increasing in weight for every size.
        for px in [10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 30, 36, 48, 72] {
            let mut prev = apca_threshold(px * 1024, 100);
            for weight in (125_u16..=900).step_by(25) {
                let cur = apca_threshold(px * 1024, weight);
                assert!(
                    cur <= prev,
                    "{px}px: threshold rose from {prev} to {cur} at weight {weight}"
                );
                prev = cur;
            }
        }

        // Extreme / out-of-range inputs are total and clamped.
        assert_eq!(apca_threshold(i32::MIN, 0), 900);
        assert_eq!(apca_threshold(0, 400), 900);
        assert_eq!(apca_threshold(i32::MAX, u16::MAX), APCA_HEADING);
    }

    #[test]
    fn existing_wcag_ratio_is_unchanged() {
        assert_eq!(ratio(BLACK, WHITE), 2100);
        assert_eq!(ratio(WHITE, BLACK), 2100);
        assert_eq!(ratio(WHITE, WHITE), 100);
    }
}
