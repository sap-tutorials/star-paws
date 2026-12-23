//! Roster, buffs, and contextual Comms Window dialogue for all 21 SAP Developer Advocate Co-Pilots.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetroSkin {
    Modern,
    Nes8Bit,
    Atari2600,
}

impl RetroSkin {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Modern => Self::Nes8Bit,
            Self::Nes8Bit => Self::Atari2600,
            Self::Atari2600 => Self::Modern,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Modern => "Modern HD",
            Self::Nes8Bit => "8-Bit NES CRT",
            Self::Atari2600 => "Atari 2600 CRT",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CopilotModifiers {
    pub fire_rate_mult: f32,
    pub bolt_speed_mult: f32,
    pub bolt_damage_mult: f32,
    pub agility_mult: f32,
    pub boost_regen_mult: f32,
    pub shield_regen_mult: f32,
    pub damage_taken_mult: f32,
    pub pickup_radius_mult: f32,
    pub lock_speed_mult: f32,
    pub extra_lock_targets: usize,
    pub combo_timer_mult: f32,
    pub thief_slow_mult: f32,
    pub score_mult: f32,
    pub start_weapon_tier: u8,
    pub reflect_homing: bool,
    pub roll_mine_shockwave: bool,
    pub boost_wing_blasters: bool,
    pub sector_aegis_charge: bool,
    pub candy_heal_every_5: bool,
    pub crit_weakpoint_bonus: f32,
    pub asteroid_candy_bonus: bool,
}

impl Default for CopilotModifiers {
    fn default() -> Self {
        Self {
            fire_rate_mult: 1.0,
            bolt_speed_mult: 1.0,
            bolt_damage_mult: 1.0,
            agility_mult: 1.0,
            boost_regen_mult: 1.0,
            shield_regen_mult: 1.0,
            damage_taken_mult: 1.0,
            pickup_radius_mult: 1.0,
            lock_speed_mult: 1.0,
            extra_lock_targets: 0,
            combo_timer_mult: 1.0,
            thief_slow_mult: 1.0,
            score_mult: 1.0,
            start_weapon_tier: 1,
            reflect_homing: false,
            roll_mine_shockwave: false,
            boost_wing_blasters: false,
            sector_aegis_charge: false,
            candy_heal_every_5: false,
            crit_weakpoint_bonus: 1.0,
            asteroid_candy_bonus: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CopilotLines {
    pub launch: &'static str,
    pub thief_alert: &'static str,
    pub powerup: &'static str,
    pub nice_shot: &'static str,
    pub low_hull: &'static str,
    pub boss_intro: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct CopilotSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub callsign: &'static str,
    pub buff_title: &'static str,
    pub buff_desc: &'static str,
    pub accent_hex: &'static str,
    pub supports_retro_skins: bool,
    pub mods: CopilotModifiers,
    pub lines: CopilotLines,
}

const DEFAULT_MODS: CopilotModifiers = CopilotModifiers {
    fire_rate_mult: 1.0,
    bolt_speed_mult: 1.0,
    bolt_damage_mult: 1.0,
    agility_mult: 1.0,
    boost_regen_mult: 1.0,
    shield_regen_mult: 1.0,
    damage_taken_mult: 1.0,
    pickup_radius_mult: 1.0,
    lock_speed_mult: 1.0,
    extra_lock_targets: 0,
    combo_timer_mult: 1.0,
    thief_slow_mult: 1.0,
    score_mult: 1.0,
    start_weapon_tier: 1,
    reflect_homing: false,
    roll_mine_shockwave: false,
    boost_wing_blasters: false,
    sector_aegis_charge: false,
    candy_heal_every_5: false,
    crit_weakpoint_bonus: 1.0,
    asteroid_candy_bonus: false,
};

pub const COPILOTS: [CopilotSpec; 21] = [
    CopilotSpec {
        id: "thomas_jung",
        name: "Thomas Jung",
        callsign: "CAPitan Star-Architect",
        buff_title: "Full-Stack Sleigh Command",
        buff_desc: "+15% Blaster Damage, +15% Shield Regen & +25% Gift Magnet",
        accent_hex: "#33a8ff",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            bolt_damage_mult: 1.15,
            shield_regen_mult: 1.15,
            pickup_radius_mult: 1.25,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Sleigh-Fighter systems nominal, Kasimir! Let's deliver these holiday gifts cleanly.",
            thief_alert: "Krampus Grappler locking onto a gift crate—break their tractor beam!",
            powerup: "Candy Cane core online! Blaster throughput just scaled horizontally!",
            nice_shot: "Direct hit! That's how we keep the space lanes clean-core!",
            low_hull: "Shields dropping—hit Barrel Roll to deflect incoming plasma!",
            boss_intro: "Mecha-Krampus Dreadnought ahead! Target the three shield crystals first!",
        },
    },
    CopilotSpec {
        id: "dj",
        name: "DJ Adams",
        callsign: "Terminal Velocity",
        buff_title: "Functional Laser Reflection",
        buff_desc: "Barrel Roll reflects enemy plasma as homing bolts +15% Fire Rate",
        accent_hex: "#38e8ff",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            fire_rate_mult: 1.15,
            reflect_homing: true,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "pipes connected, stdin locked, blasters piped to /dev/krampus. Fly sharp, Kasimir!",
            thief_alert: "Alert! Uninvited consumer trying to pop a gift off our queue!",
            powerup: "Sweet peppermint pipeline upgrade! Pure functional firepower!",
            nice_shot: "Clean composition, Kasimir—zero side effects on our hull!",
            low_hull: "Hull integrity low! Barrel roll and map their lasers right back at them!",
            boss_intro: "Look at the size of that monolith... let's decompose its shield nodes!",
        },
    },
    CopilotSpec {
        id: "rich",
        name: "Rich Heilman",
        callsign: "ABAP Vanguard",
        buff_title: "Clean-Core Titanium Plating",
        buff_desc: "-28% Hull Damage Taken & +20% Blaster Bolt Impact",
        accent_hex: "#ffbe3b",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            damage_taken_mult: 0.72,
            bolt_damage_mult: 1.20,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Armor plates Tier-1 certified, Kasimir! Nothing's denting this sleigh tonight!",
            thief_alert: "Hey! That Krampus barge is trying to transport our gifts without ATC checks!",
            powerup: "Candy Cane powerup acquired—blasters upgraded to modern syntax!",
            nice_shot: "Boom! Refactored that raider straight into stardust!",
            low_hull: "Watch those coal mines, buddy—even titanium plating has limits!",
            boss_intro: "Time to retire that legacy Dreadnought once and for all, Kasimir!",
        },
    },
    CopilotSpec {
        id: "josh",
        name: "Josh Bentley",
        callsign: "Blue-Beard Nebula",
        buff_title: "Hype-Wave Gift Multiplier",
        buff_desc: "2x Gift Rescue Combo Window & +20% Score Multiplier",
        accent_hex: "#29b6f6",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            combo_timer_mult: 2.0,
            score_mult: 1.20,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "WOOOO! Holiday engines purring louder than Kasimir! Let's light up the nebula!",
            thief_alert: "Not on our watch! Save that shiny holiday gift box, Kasimir!",
            powerup: "CANDY CANE OVERDRIVE! Keep that combo streak rolling!",
            nice_shot: "Spectacular shot! The whole galaxy felt that holiday cheer!",
            low_hull: "Whoa, bumpy turbulence! Spin those sleigh runners out of danger!",
            boss_intro: "Main event time! Let's show Mecha-Krampus what community spirit looks like!",
        },
    },
    CopilotSpec {
        id: "antonio",
        name: "Antonio Maradiaga",
        callsign: "Espresso Interceptor",
        buff_title: "No Coffee, No Workie Thrusters",
        buff_desc: "+45% Boost Recharge Speed & +15% Sleigh Banking Agility",
        accent_hex: "#ffd54f",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            boost_regen_mult: 1.45,
            agility_mult: 1.15,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Double espresso injected into the hyperdrive! No coffee, no workie—let's fly!",
            thief_alert: "Gift thief at 12 o'clock! Hit Boost and run them down!",
            powerup: "Peppermint + caffeine = unstoppable sleigh velocity!",
            nice_shot: "Smooth integration, Kasimir! Raider disconnected!",
            low_hull: "Shields jittering! Use that extra Boost juice to weave clear!",
            boss_intro: "Dreadnought dead ahead! Full throttle through the trench!",
        },
    },
    CopilotSpec {
        id: "thomas_grassl",
        name: "Thomas Grassl",
        callsign: "Arcade Commander",
        buff_title: "Retro High-Score Legend",
        buff_desc: "+25% Arcade Score Bonus + Toggleable NES / Atari CRT Mode!",
        accent_hex: "#ff7043",
        supports_retro_skins: true,
        mods: CopilotModifiers {
            score_mult: 1.25,
            bolt_speed_mult: 1.15,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Quarter inserted, Kasimir! All developer advocates standing by—let's set a record!",
            thief_alert: "Krampus is going for the community gifts—intercept immediately!",
            powerup: "Classic arcade powerup! Keep stacking those Candy Canes!",
            nice_shot: "Bullseye! Straight out of the 1983 Star Wars arcade cabinet!",
            low_hull: "Careful Kasimir—protect our last shield bar and barrel roll!",
            boss_intro: "Final Boss wave! Aim for the Dreadnought's glowing weak points!",
        },
    },
    CopilotSpec {
        id: "ajay",
        name: "Ajay Soreng",
        callsign: "Solar Flare",
        buff_title: "Supernova Peppermint Bolts",
        buff_desc: "+28% Laser Velocity & +22% Primary Blaster Damage",
        accent_hex: "#ff9800",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            bolt_speed_mult: 1.28,
            bolt_damage_mult: 1.22,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Solar capacitors charged! Every Peppermint bolt is blazing hot, Kasimir!",
            thief_alert: "Spotted a Grappler trying to swipe a gift—lead the target and fire!",
            powerup: "Solar-mint fusion! Our blasters can punch through anything now!",
            nice_shot: "Clean vaporize! Keep that reticle centered!",
            low_hull: "Thermal shields running low—evasive barrel roll now!",
            boss_intro: "Mecha-Krampus armor looks thick, but our solar blasters burn hotter!",
        },
    },
    CopilotSpec {
        id: "daniel",
        name: "Daniel Wroblewski",
        callsign: "Lexicon Tactician",
        buff_title: "Precision Lock-On Computer",
        buff_desc: "+45% Faster Charge Torpedo Lock & +1 Extra Lock Target",
        accent_hex: "#64b5f6",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            lock_speed_mult: 1.45,
            extra_lock_targets: 1,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Targeting dictionary loaded! Hold Charge-Fire to paint multiple raiders, Kasimir!",
            thief_alert: "By definition, that gift belongs to the community—lock torpedo on the thief!",
            powerup: "Candy Cane indexed! Weapon precision just jumped an order of magnitude!",
            nice_shot: "Textbook trajectory! Zero syntax errors on that shot!",
            low_hull: "Warning: shield semantics degrading! Execute a barrel roll!",
            boss_intro: "Three shield nodes on that Dreadnought—multi-lock torpedo will shred them!",
        },
    },
    CopilotSpec {
        id: "eberechukwu",
        name: "Eberechukwu Nwaobiora",
        callsign: "Starlight Aegis",
        buff_title: "Harmonic Shield Recharge",
        buff_desc: "+45% Faster Shield Regeneration & +15% Pickup Radius",
        accent_hex: "#ffd740",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            shield_regen_mult: 1.45,
            pickup_radius_mult: 1.15,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Starlight shields humming in harmony, Kasimir! Fly bold and bright!",
            thief_alert: "Eyes sharp! Krampus thief pulling a gift upward—cut them off!",
            powerup: "Radiant Candy Cane boost! Sleigh systems shining at 100%!",
            nice_shot: "Brilliant strike, Kasimir! The stars are cheering for us!",
            low_hull: "Dodge clear for two seconds—I'm cycling fast shield recovery now!",
            boss_intro: "Stay steady against the Dreadnought barrage; my shields have your back!",
        },
    },
    CopilotSpec {
        id: "ian",
        name: "Ian Thain",
        callsign: "Boundary Striker",
        buff_title: "Six-Run Shockwave Roll",
        buff_desc: "Barrel Roll triggers an EMP pulse that shatters nearby Coal Mines",
        accent_hex: "#ef5350",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            roll_mine_shockwave: true,
            agility_mult: 1.12,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Stepping up to the crease, Kasimir! Let's knock Krampus right out of the sector!",
            thief_alert: "Bouncer incoming—that Grappler's stealing a gift! Knock 'em for six!",
            powerup: "Sweet Candy Cane century! Blasters swinging hard!",
            nice_shot: "Clean bowled! Right through their defenses!",
            low_hull: "Sticky wicket! Trigger Barrel Roll—my shockwave clears nearby mines!",
            boss_intro: "Final innings against the Dreadnought! Aim straight down the corridor!",
        },
    },
    CopilotSpec {
        id: "kevin",
        name: "Kevin Muessig",
        callsign: "Wingman Prime",
        buff_title: "Boost Wing-Pod Blasters",
        buff_desc: "Fires rapid auxiliary side-cannons automatically while Boosting",
        accent_hex: "#4dd0e1",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            boost_wing_blasters: true,
            boost_regen_mult: 1.20,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Mobile wing-pods synced to your sleigh, Kasimir! Hit Boost to unleash extra fire!",
            thief_alert: "Bogey snatching a gift crate—punch Boost and light 'em up!",
            powerup: "Native Candy Cane performance! Smooth 120 FPS holiday action!",
            nice_shot: "Crispy shot! Wing-pods right on target!",
            low_hull: "Taking flak—roll left and let shields stabilize!",
            boss_intro: "Dreadnought ahead! Boost-strafe its shield generators with our wing-pods!",
        },
    },
    CopilotSpec {
        id: "mamikee",
        name: "Mamikee Kanneh",
        callsign: "Gravity Weaver",
        buff_title: "Super-Magnet Gift Harvester",
        buff_desc: "2.4x Pickup Magnet Radius for Candy Canes & Drifting Gifts",
        accent_hex: "#ab47bc",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            pickup_radius_mult: 2.4,
            score_mult: 1.10,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Holiday tractor-magnet online! Candy Canes and Gifts will practically fly to us!",
            thief_alert: "Hands off our presents! Blast that Grappler so my magnet reels the gift in!",
            powerup: "Magnet snagged another Candy Cane! Keep shining, Kasimir!",
            nice_shot: "Gorgeous hit! Another wave cleared!",
            low_hull: "Watch your whiskers, Kasimir! Spin clear of that crossfire!",
            boss_intro: "There's Mecha-Krampus! Let's take back every last holiday gift!",
        },
    },
    CopilotSpec {
        id: "michelle",
        name: "Michelle Moudy",
        callsign: "Emerald Guardian",
        buff_title: "Zero-Trust Aegis Barrier",
        buff_desc: "Blocks the first heavy collision or boss hit in every Sector",
        accent_hex: "#66bb6a",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            sector_aegis_charge: true,
            damage_taken_mult: 0.88,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Emerald Aegis bubble charged for this sector, Kasimir! Fly fearless!",
            thief_alert: "Unauthorized access on Gift Crate #4! Deny that Krampus thief!",
            powerup: "Candy Cane verified! Firepower elevated!",
            nice_shot: "Threat neutralized! Community cheer 100% protected!",
            low_hull: "Aegis spent—barrel roll through the asteroids until next sector!",
            boss_intro: "Fresh Aegis barrier ready for the Dreadnought! Give Krampus everything we've got!",
        },
    },
    CopilotSpec {
        id: "nico",
        name: "Nico Schoenteich",
        callsign: "Kyma Thruster",
        buff_title: "Cloud-Native Vector Jets",
        buff_desc: "+30% Sleigh Maneuverability & +20% Boost Efficiency",
        accent_hex: "#26c6da",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            agility_mult: 1.30,
            boost_regen_mult: 1.20,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: " Thruster pods orchestrated, Kasimir! Banking response is razor-sharp!",
            thief_alert: "Gift thief scaling away—cut across the lane and intercept!",
            powerup: "Candy Cane autoscaled our blasters! Love to see it!",
            nice_shot: "Zero-latency bullseye! Raiders can't track your turns!",
            low_hull: "Pod health dipping—use our extra agility to slip between shots!",
            boss_intro: "Trench run time! Thread those Dreadnought pylons at full speed!",
        },
    },
    CopilotSpec {
        id: "nora",
        name: "Nora von Thenen",
        callsign: "Neural Nova",
        buff_title: "AI Swarm Lock-On",
        buff_desc: "Charge Torpedo locks onto +2 Extra Targets simultaneously",
        accent_hex: "#00e5ff",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            extra_lock_targets: 2,
            lock_speed_mult: 1.25,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Neural targeting mesh synced with Kasimir's whiskers! Multi-lock ready!",
            thief_alert: "Anomaly detected: Krampus Grappler abducting a gift! Painting target now!",
            powerup: "Neural Candy Cane boost! Model weights optimized for maximum sparkle!",
            nice_shot: "Inference complete: Krampus raider = 0% remaining!",
            low_hull: "Hull sensors flashing red—evasive roll recommended!",
            boss_intro: "Neural scan locked all three Dreadnought shield nodes—unleash Charge Torpedoes!",
        },
    },
    CopilotSpec {
        id: "rekha",
        name: "Rekha DR",
        callsign: "Process Phoenix",
        buff_title: "Automated Sleigh Repair",
        buff_desc: "Every Candy Cane restores +22% Shield Hull +12% Fire Rate",
        accent_hex: "#ffa726",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            candy_heal_every_5: true,
            fire_rate_mult: 1.12,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Auto-repair workflows armed, Kasimir! Every Candy Cane patches our sleigh hull!",
            thief_alert: "Exception triggered: Krampus stealing a gift! Reroute blasters there!",
            powerup: "Candy Cane workflow complete—weapons boosted AND hull patched!",
            nice_shot: "Seamless execution! Target cleared right on schedule!",
            low_hull: "Grab the next Candy Cane ring—my repair bots will top up our shields!",
            boss_intro: "Final process step: dismantle the Mecha-Krampus Dreadnought!",
        },
    },
    CopilotSpec {
        id: "riley",
        name: "Riley Rainey",
        callsign: "Starlight Paladin",
        buff_title: "Tactical Weak-Point Scanner",
        buff_desc: "+35% Critical Damage against Gift-Thieves & Dreadnought Cores",
        accent_hex: "#90caf9",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            crit_weakpoint_bonus: 1.35,
            bolt_speed_mult: 1.15,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Flight telemetry calibrated, Kasimir! Structural weak points highlighted on HUD!",
            thief_alert: "Heavy Grappler spotted! My scanner boosted our damage against its hull!",
            powerup: "Candy Cane ordnance online! Sleigh firepower looking formidable!",
            nice_shot: "Precision strike right on the seam! Textbook flying, Kasimir!",
            low_hull: "Watch your six—bank hard and barrel roll out of that lane!",
            boss_intro: "My scanner sees hairline fractures in the Dreadnought core—hit it hard!",
        },
    },
    CopilotSpec {
        id: "sheena",
        name: "Sheena M K",
        callsign: "Crimson Valkyrie",
        buff_title: "Peppermint Rapid-Compiler",
        buff_desc: "+28% Primary Holiday Blaster Fire Rate",
        accent_hex: "#ff5252",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            fire_rate_mult: 1.28,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Blaster barrels overclocked, Kasimir! Hold fire for a wall of holiday lasers!",
            thief_alert: "Krampus thief trying to run with a present—shower them in peppermint bolts!",
            powerup: "Rapid-fire + Candy Cane spread?! Nothing can get past us now!",
            nice_shot: "Shredded in mid-flight! Awesome reflexes, Kasimir!",
            low_hull: "Hull warning! Spin into a Barrel Roll and keep firing!",
            boss_intro: "Pour non-stop rapid fire into those Dreadnought shield crystals!",
        },
    },
    CopilotSpec {
        id: "shilpa",
        name: "Shilpa Shankar",
        callsign: "Nexus Anchor",
        buff_title: "Counter-Tractor Dampener",
        buff_desc: "Slows Krampus Gift-Thieves by 40% & +20% Gift Rescue Score",
        accent_hex: "#ec407a",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            thief_slow_mult: 0.60,
            score_mult: 1.12,
            pickup_radius_mult: 1.20,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Integration dampeners online! Krampus thieves won't escape easily tonight!",
            thief_alert: "I'm jamming that Grappler's tractor beam—take the shot and save the gift!",
            powerup: "Candy Cane connected! All sleigh channels synced!",
            nice_shot: "Target decoupled! Gift crate safe and sound!",
            low_hull: "Turbulence spiking—roll clear so shields can stabilize!",
            boss_intro: "We protected the convoy all the way here—now let's finish Krampus!",
        },
    },
    CopilotSpec {
        id: "shrini",
        name: "Shrini",
        callsign: "Twin-Nova",
        buff_title: "Pre-Loaded Twin Holly Cannons",
        buff_desc: "Start every run already upgraded to Tier-2 Twin Holly Lasers!",
        accent_hex: "#42a5f5",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            start_weapon_tier: 2,
            bolt_damage_mult: 1.08,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Why start single-barrel? I pre-wired Twin Holly Lasers before takeoff, Kasimir!",
            thief_alert: "Double barrels on that Gift-Grappler—don't let them warp out!",
            powerup: "Already jumping straight to Tier-3 Hyper-Starburst! Let's go!",
            nice_shot: "Twin-linked perfection! Scratch one Krampus raider!",
            low_hull: "Shields critical—hit Barrel Roll to keep our weapon tier online!",
            boss_intro: "Twin cannons hot! Carve right through the Dreadnought trench!",
        },
    },
    CopilotSpec {
        id: "vitaliy",
        name: "Vitaliy Rudnytskiy",
        callsign: "Comet Pathfinder",
        buff_title: "Cosmic Data Miner",
        buff_desc: "Shattered Asteroids drop bonus Candy Sparks & +20% Score",
        accent_hex: "#7e57c2",
        supports_retro_skins: false,
        mods: CopilotModifiers {
            asteroid_candy_bonus: true,
            score_mult: 1.20,
            pickup_radius_mult: 1.20,
            ..DEFAULT_MODS
        },
        lines: CopilotLines {
            launch: "Deep-space sensors online! Even these frosted asteroids hide holiday stardust!",
            thief_alert: "Spatial alert: Krampus Grappler towing a gift vector upward—intercept!",
            powerup: "Sweet cosmic Candy Cane! Analytics predict 100% chance of Krampus defeat!",
            nice_shot: "Shattered! Bonus stardust harvested from the debris field!",
            low_hull: "Watch those ice comets and coal mines—bank hard, Kasimir!",
            boss_intro: "Massive spatial signature ahead: the Krampus Dreadnought! Aim for the core!",
        },
    },
];

#[must_use]
pub fn portrait_url(copilot_idx: usize, retro_skin: RetroSkin) -> String {
    let spec = &COPILOTS[copilot_idx.min(COPILOTS.len() - 1)];
    if spec.supports_retro_skins {
        match retro_skin {
            RetroSkin::Modern => format!("/assets/copilots/{}.webp", spec.id),
            RetroSkin::Nes8Bit => "/assets/copilots/thomas_grassl_nes.webp".to_string(),
            RetroSkin::Atari2600 => "/assets/copilots/thomas_grassl_atari.webp".to_string(),
        }
    } else {
        format!("/assets/copilots/{}.webp", spec.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_has_all_21_advocates_and_packed_portraits() {
        assert_eq!(COPILOTS.len(), 21);
        for c in &COPILOTS {
            let webp = std::path::Path::new("../../site/static/assets/copilots")
                .join(format!("{}.webp", c.id));
            assert!(
                webp.is_file(),
                "missing packed portrait for {}: {}",
                c.id,
                webp.display()
            );
        }
    }
}
