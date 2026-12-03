use crate::engine::audio::MusicMood;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chapter {
    Childhood,
    ArnalaRaid,
    TenWinters,
    BoatBuilding,
    Voyage69,
    GanjaLand,
}

impl Chapter {
    pub const ALL: [Chapter; 6] = [
        Chapter::Childhood,
        Chapter::ArnalaRaid,
        Chapter::TenWinters,
        Chapter::BoatBuilding,
        Chapter::Voyage69,
        Chapter::GanjaLand,
    ];

    pub fn number(self) -> usize {
        match self {
            Chapter::Childhood => 1,
            Chapter::ArnalaRaid => 2,
            Chapter::TenWinters => 3,
            Chapter::BoatBuilding => 4,
            Chapter::Voyage69 => 5,
            Chapter::GanjaLand => 6,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Chapter::Childhood => "The Fields of Tabhi Pada",
            Chapter::ArnalaRaid => "The Day the Sails Came",
            Chapter::TenWinters => "Ten Winters of Revenge",
            Chapter::BoatBuilding => "A Boat for Two",
            Chapter::Voyage69 => "Sixty-Nine Days at Sea",
            Chapter::GanjaLand => "A Land Without War",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Chapter::Childhood => "CHAPTER I  •  BEFORE THE FIRE",
            Chapter::ArnalaRaid => "CHAPTER II  •  THE ARNALA RAID",
            Chapter::TenWinters => "CHAPTER III  •  THE LONG DETOUR",
            Chapter::BoatBuilding => "CHAPTER IV  •  ANOTHER KIND OF STRENGTH",
            Chapter::Voyage69 => "CHAPTER V  •  BEYOND THE HORIZON",
            Chapter::GanjaLand => "CHAPTER VI  •  GANJA LAND",
        }
    }

    pub fn mood(self) -> MusicMood {
        match self {
            Chapter::Childhood => MusicMood::PeacefulTabhiPada,
            Chapter::ArnalaRaid => MusicMood::ArnalaRaid,
            Chapter::TenWinters => MusicMood::TenYearsRevenge,
            Chapter::BoatBuilding => MusicMood::BoatBuilding,
            Chapter::Voyage69 => MusicMood::OceanVoyage,
            Chapter::GanjaLand => MusicMood::GangalandPeace,
        }
    }

    pub fn from_preview(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "childhood" | "1" => Some(Self::Childhood),
            "raid" | "2" => Some(Self::ArnalaRaid),
            "revenge" | "3" => Some(Self::TenWinters),
            "boat" | "4" => Some(Self::BoatBuilding),
            "voyage" | "5" => Some(Self::Voyage69),
            "ganja" | "ganjaland" | "farm" | "6" => Some(Self::GanjaLand),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DialogueLine {
    pub speaker: &'static str,
    pub text: &'static str,
    pub color: [f32; 4],
}

pub const GOLD: [f32; 4] = [0.95, 0.76, 0.36, 1.0];
pub const SURAJ: [f32; 4] = [0.46, 0.72, 0.86, 1.0];
pub const ROHIT: [f32; 4] = [0.82, 0.62, 0.34, 1.0];
pub const SHLOK: [f32; 4] = [0.94, 0.54, 0.66, 1.0];
pub const VARDHAN: [f32; 4] = [0.76, 0.40, 0.34, 1.0];
pub const FAMILY: [f32; 4] = [0.62, 0.88, 0.54, 1.0];

const fn line(speaker: &'static str, text: &'static str, color: [f32; 4]) -> DialogueLine {
    DialogueLine { speaker, text, color }
}

pub fn opening() -> Vec<DialogueLine> {
    vec![
        line("NARRATOR", "On the western coast of India lay Tabhi Pada, a village of rice fields, salt wind and quiet evenings. There, a boy named Suraj knew neither hatred nor war.", GOLD),
        line("ROHIT", "Suraj, my son, a strong back can carry grain or a sword. Only one of those will feed you when you are old.", ROHIT),
        line("SURAJ", "Then I will carry the grain, Baba. And tomorrow you can teach me to sail!", SURAJ),
    ]
}

pub fn rohit_before_raid() -> Vec<DialogueLine> {
    vec![
        line("ROHIT", "The monsoon was kind this year. Shlok Parmar has been waiting by the fields; perhaps you can help her gather the harvest.", ROHIT),
        line("SURAJ", "Do you hear that, Baba? Drums... beyond the headland.", SURAJ),
        line("NARRATOR", "Red and black sails rounded the point. The Vikings of Arnala had come to Tabhi Pada.", GOLD),
    ]
}

pub fn raid_opening() -> Vec<DialogueLine> {
    vec![
        line("VARDHAN", "I am Vardhan of Arnala. Leave your weapons, and your chief may decide how this ends.", VARDHAN),
        line("ROHIT", "Tabhi Pada has no king. Only families. Suraj—stay behind me.", ROHIT),
        line("NARRATOR", "Rohit held the raiders back so the villagers could escape. Vardhan's sword found him before Suraj could reach his side.", GOLD),
        line("SURAJ", "Baba! ... Vardhan! Look at me! I will not run from you!", SURAJ),
    ]
}

pub fn first_duel_end() -> Vec<DialogueLine> {
    vec![
        line("VARDHAN", "Enough, boy. Your father died standing. Do not waste the life he gave you by dying on your knees.", VARDHAN),
        line("SURAJ", "One day I will be strong enough. I will cross every sea and find you again.", SURAJ),
        line("NARRATOR", "Suraj mistook revenge for a road home. It would become a road without an end.", GOLD),
    ]
}

pub fn revenge_year(year: u32) -> Option<Vec<DialogueLine>> {
    match year {
        4 => Some(vec![
            line("NARRATOR", "Four winters. Suraj learned to read an enemy's shoulders, to turn steel aside, to keep moving when grief told him to stop.", GOLD),
            line("SHLOK PARMAR", "You write of battles in every letter, Suraj. You never write whether you have eaten, or slept, or laughed.", SHLOK),
        ]),
        7 => Some(vec![
            line("NARRATOR", "Seven winters. The boy from Tabhi Pada had become a feared duelist. Peace had become a language he no longer spoke.", GOLD),
            line("SURAJ", "When Vardhan falls, this weight will fall with him. It has to.", SURAJ),
        ]),
        _ => None,
    }
}

pub fn revenge_end() -> Vec<DialogueLine> {
    vec![
        line("VARDHAN", "Ten years, Suraj. You have hunted me across half the world. Tell me—what will remain when this duel is over?", VARDHAN),
        line("SURAJ", "Ten years... I thought every duel would bring Baba back. I never asked who I was becoming without him.", SURAJ),
        line("VARDHAN", "Your vengeance is yours. I cannot return those winters to you. But you can choose what grows in the next one.", VARDHAN),
        line("NARRATOR", "Suraj lowered his sword. For the first time in ten years, he heard the wind instead of the war inside it.", GOLD),
        line("SHLOK PARMAR", "There are stories of an island beyond the western horizon. Ganja Land—green all year, with soil no army has ever marched across. We could build a boat. Together.", SHLOK),
        line("SURAJ", "No more revenge. Let us make something that can outlive us.", SURAJ),
    ]
}

pub fn boat_ready() -> Vec<DialogueLine> {
    vec![
        line("SHLOK PARMAR", "You shaped the hull, I stitched the sail. Six lengths of good timber, sixty-nine measures of courage. She is ready.", SHLOK),
        line("SURAJ", "If the stories are wrong, there may be nothing beyond the horizon.", SURAJ),
        line("SHLOK PARMAR", "Then we will discover that together too. But I packed seeds. I intend to need them.", SHLOK),
    ]
}

pub fn voyage_entry(day: u32) -> Option<Vec<DialogueLine>> {
    match day {
        1 => Some(vec![
            line("NARRATOR", "DAY 1 — The coast disappeared behind them. Suraj and Shlok Parmar steered toward a place neither had ever seen.", GOLD),
            line("SHLOK PARMAR", "Keep the bow into the larger waves. I will watch the sail. You watch the water.", SHLOK),
        ]),
        23 => Some(vec![
            line("NARRATOR", "DAY 23 — Storms split the horizon. The little boat climbed black walls of water and descended into valleys of foam.", GOLD),
            line("SURAJ", "I have faced armed men with less fear than this sea!", SURAJ),
            line("SHLOK PARMAR", "The sea is not your enemy, Suraj. It does not hate you. That is why you must listen instead of fight.", SHLOK),
        ]),
        46 => Some(vec![
            line("NARRATOR", "DAY 46 — Beneath a green aurora, they repaired the sail and shared the last sweet fruit from home.", GOLD),
            line("SURAJ", "Baba would have liked you. I wish I had told you that before we left.", SURAJ),
            line("SHLOK PARMAR", "You just did. And when we find our land, we will tell our children about him.", SHLOK),
        ]),
        68 => Some(vec![
            line("NARRATOR", "DAY 68 — Birds at dawn. Not the black birds that followed raiding ships, but white island terns.", GOLD),
            line("SHLOK PARMAR", "Suraj... green on the horizon. Not a sail. Land!", SHLOK),
        ]),
        _ => None,
    }
}

pub fn arrival() -> Vec<DialogueLine> {
    vec![
        line("NARRATOR", "DAY 69 — After sixty-nine days, their boat touched the shore of Ganja Land. The island was real.", GOLD),
        line("SURAJ", "We crossed all that water... and I do not want to hold a sword ever again.", SURAJ),
        line("SHLOK PARMAR", "Then hold this hoe. The first field will be small. Our life here does not have to be.", SHLOK),
    ]
}

pub fn first_harvest() -> Vec<DialogueLine> {
    vec![
        line("SHLOK PARMAR", "Look what your hands made, Suraj. No one had to lose anything for this harvest to exist.", SHLOK),
        line("SURAJ", "Baba tried to tell me. A warrior can take a harvest in an hour. A farmer must be patient enough to make one.", SURAJ),
        line("NARRATOR", "Seasons turned. Their small field became a farm, their boat became a memory, and their home filled with laughter.", GOLD),
    ]
}

pub fn family_ending() -> Vec<DialogueLine> {
    vec![
        line("RAJ", "Papa! Sangitha says she can carry more grain than me. Tell her Gracious is not stronger than everyone!", FAMILY),
        line("SANGITHA 'GRACIOUS'", "I am stronger at carrying smiles. Raj is still learning.", FAMILY),
        line("SURAJ", "Then you are both unbeaten. Come—the evening is cool, and your mother has made dinner.", SURAJ),
        line("SHLOK PARMAR", "You once crossed the world looking for an ending, Suraj. Was this it?", SHLOK),
        line("SURAJ", "No. This is the first day I stopped needing one.", SURAJ),
        line("NARRATOR", "Suraj, Shlok Parmar, Raj and Sangitha—called Gracious—lived their lives peacefully on Ganja Land. Suraj had no enemies there. Only a family, a field, and time.", GOLD),
    ]
}

pub fn story_summary() -> &'static str {
    "From the ashes of Tabhi Pada to the green shores of Ganja Land: Suraj's ten-year war ends where his life finally begins."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saga_has_six_ordered_chapters() {
        assert_eq!(Chapter::ALL.len(), 6);
        for (index, chapter) in Chapter::ALL.into_iter().enumerate() {
            assert_eq!(chapter.number(), index + 1);
        }
    }

    #[test]
    fn voyage_is_exactly_sixty_nine_days() {
        let entries: Vec<u32> = (1..=69).filter(|&day| voyage_entry(day).is_some()).collect();
        assert_eq!(entries, [1, 23, 46, 68]);
        assert!(arrival()[0].text.contains("DAY 69"));
    }

    #[test]
    fn every_requested_character_appears_in_the_ending() {
        let ending = family_ending();
        let text = ending.iter().map(|line| line.text).collect::<Vec<_>>().join(" ");
        for name in ["Suraj", "Shlok Parmar", "Raj", "Sangitha", "Gracious"] {
            assert!(text.contains(name), "missing {name}");
        }
    }
}
