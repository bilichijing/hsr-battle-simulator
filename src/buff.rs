use crate::stats::StatBonus;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuffTickKind {
    Permanent,
    /// Decrements at the start of the CASTER's normal turn (e.g. Astra Skill02/Skill03/LC23067, Huohuo 禳命)
    SourceTurnStart,
    /// Decrements at the end of the TARGET's normal turn (e.g. Huohuo Ult ATK, 134 4pc, 23066 Wave/Hunt, 125 4pc, RobinS A2)
    TargetTurnEnd,
    /// Decrements at the start of the TARGET's normal turn (e.g. RobinS 特邀嘉宾)
    TargetTurnStart,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Buff {
    pub key: String,
    pub name: String,
    pub source_id: String,
    pub target_id: String,
    pub tick_kind: BuffTickKind,
    pub remaining_turns: u32,
    pub stacks: u32,
    pub max_stacks: u32,
    pub bonus_per_stack: StatBonus,
    pub is_positive: bool,
    /// If gained during the target's own active turn via Ult/ally, HSR skips the first TargetTurnEnd tick
    pub skip_next_end_tick: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BuffManager {
    pub buffs: Vec<Buff>,
}

impl BuffManager {
    /// Add or refresh a buff (same key + target_id replaces/refreshes).
    pub fn upsert(&mut self, buff: Buff) {
        if let Some(existing) = self
            .buffs
            .iter_mut()
            .find(|b| b.key == buff.key && b.target_id == buff.target_id)
        {
            *existing = buff;
        } else {
            self.buffs.push(buff);
        }
    }

    /// Add stacks to an existing buff (clamped to max_stacks) and refresh remaining_turns.
    pub fn add_stacks(&mut self, mut buff: Buff, add: u32) {
        if let Some(existing) = self
            .buffs
            .iter_mut()
            .find(|b| b.key == buff.key && b.target_id == buff.target_id)
        {
            existing.stacks = (existing.stacks + add).min(existing.max_stacks);
            existing.remaining_turns = buff.remaining_turns;
            existing.bonus_per_stack = buff.bonus_per_stack;
        } else {
            buff.stacks = add.min(buff.max_stacks);
            self.buffs.push(buff);
        }
    }

    pub fn remove_key(&mut self, key: &str, target_id: &str) {
        self.buffs
            .retain(|b| !(b.key == key && b.target_id == target_id));
    }

    pub fn remove_all_by_key(&mut self, key: &str) {
        self.buffs.retain(|b| b.key != key);
    }

    pub fn has_key(&self, key: &str, target_id: &str) -> bool {
        self.buffs
            .iter()
            .any(|b| b.key == key && b.target_id == target_id)
    }

    pub fn get(&self, key: &str, target_id: &str) -> Option<&Buff> {
        self.buffs
            .iter()
            .find(|b| b.key == key && b.target_id == target_id)
    }

    pub fn stacks_of(&self, key: &str, target_id: &str) -> u32 {
        self.get(key, target_id).map(|b| b.stacks).unwrap_or(0)
    }

    /// Called at the start of `actor_id`'s NORMAL turn (NOT extra turn!).
    /// Returns keys of expired buffs for side-effect cleanup.
    pub fn tick_turn_start(&mut self, actor_id: &str) -> Vec<(String, String)> {
        let mut expired = Vec::new();
        for b in &mut self.buffs {
            let should_tick = match b.tick_kind {
                BuffTickKind::SourceTurnStart => b.source_id == actor_id,
                BuffTickKind::TargetTurnStart => b.target_id == actor_id,
                _ => false,
            };
            if should_tick {
                if b.remaining_turns > 0 {
                    b.remaining_turns -= 1;
                }
                if b.remaining_turns == 0 {
                    expired.push((b.key.clone(), b.target_id.clone()));
                }
            }
        }
        self.buffs.retain(|b| {
            b.tick_kind == BuffTickKind::Permanent || b.remaining_turns > 0
        });
        expired
    }

    /// Called at the end of `actor_id`'s NORMAL turn (NOT extra turn!).
    pub fn tick_turn_end(&mut self, actor_id: &str) -> Vec<(String, String)> {
        let mut expired = Vec::new();
        for b in &mut self.buffs {
            if b.tick_kind == BuffTickKind::TargetTurnEnd && b.target_id == actor_id {
                if b.skip_next_end_tick {
                    b.skip_next_end_tick = false;
                    continue;
                }
                if b.remaining_turns > 0 {
                    b.remaining_turns -= 1;
                }
                if b.remaining_turns == 0 {
                    expired.push((b.key.clone(), b.target_id.clone()));
                }
            }
        }
        self.buffs.retain(|b| {
            b.tick_kind == BuffTickKind::Permanent || b.remaining_turns > 0
        });
        expired
    }

    pub fn total_bonus_for(&self, target_id: &str) -> StatBonus {
        let mut total = StatBonus::default();
        for b in &self.buffs {
            if b.target_id == target_id {
                if b.stacks == 1 {
                    total.add_assign(&b.bonus_per_stack);
                } else if b.stacks > 1 {
                    total.add_assign(&b.bonus_per_stack.scaled(b.stacks as f64));
                }
            }
        }
        total
    }

    /// Count distinct positive buff sources (excluding `target_id` itself and non-ally sources)
    /// currently providing >= 1 active positive buff to `target_id` (used for Ellen A2 漫游模式).
    pub fn count_distinct_ally_buff_sources(&self, target_id: &str, valid_allies: &[String]) -> usize {
        let mut sources = BTreeSet::new();
        for b in &self.buffs {
            if b.target_id == target_id
                && b.is_positive
                && b.source_id != target_id
                && valid_allies.iter().any(|a| a == &b.source_id)
            {
                sources.insert(b.source_id.clone());
            }
        }
        sources.len()
    }

    pub fn list_for(&self, target_id: &str) -> Vec<&Buff> {
        self.buffs.iter().filter(|b| b.target_id == target_id).collect()
    }
}
