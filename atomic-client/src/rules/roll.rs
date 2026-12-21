use super::*;

struct Runner<'a> {
    rules: &'a RuleSet,
    ctx: &'a LootContext,
    rng: Random,
    budget: u32,
}
type EntryChoice<'a> = (&'a Entry, Option<&'a str>);

impl RuleSet {
    pub fn roll(&self, id: &str, ctx: &LootContext, seed: u64) -> Check<Vec<Product>> {
        require(
            (-20. ..=20.).contains(&ctx.luck)
                && ctx.explosion_radius.is_none_or(|v| v > 0. && v.is_finite()),
            || "invalid loot context values".into(),
        )?;
        let t = self
            .loot
            .get(id)
            .ok_or_else(|| format!("unknown or unsupported loot table {id}"))?;
        require(t.context == ctx.kind, || "wrong loot context".into())?;
        let products = Runner {
            rules: self,
            ctx,
            rng: Random(seed),
            budget: 30000,
        }
        .table(t, 0)?;
        require(
            products
                .iter()
                .all(|p| p.enchantments.is_none() || p.count == 1),
            || "cannot return a component-bearing enchantment as a stack".into(),
        )?;
        require(
            products.iter().all(|p| {
                p.instrument.is_none()
                    || (p.item == "minecraft:goat_horn" && p.count == 1 && !p.has_other_metadata())
            }),
            || "cannot return instrument metadata on a changed host, rich item, or stack".into(),
        )?;
        Ok(products)
    }
}

impl<'a> Runner<'a> {
    fn spend(&mut self) -> Check<()> {
        if self.budget == 0 {
            Err("loot operation limit exceeded".into())
        } else {
            self.budget -= 1;
            Ok(())
        }
    }
    fn pass(&mut self, conds: &[Condition]) -> Check<bool> {
        for c in conds {
            if !self.check(c)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn check(&mut self, c: &Condition) -> Check<bool> {
        self.spend()?;
        let ctx = self.ctx;
        Ok(match c {
            Condition::AllOf { terms } => self.pass(terms)?,
            Condition::AnyOf { terms } => {
                let mut p = false;
                for t in terms {
                    if self.check(t)? {
                        p = true;
                        break;
                    }
                }
                p
            }
            Condition::Inverted { term } => !self.check(term)?,
            Condition::SurvivesExplosion => ctx
                .explosion_radius
                .is_none_or(|r| self.rng.unit() <= 1. / r),
            Condition::KilledByPlayer => ctx
                .killed_by_player
                .ok_or("loot requires killed-by-player context")?,
            Condition::RandomChance { chance } => {
                let n = chance.value(&mut self.rng, false)?;
                self.rng.unit() < n
            }
            Condition::RandomChanceWithEnchantedBonus {
                enchantment,
                unenchanted,
                base,
                increment,
            } => {
                let level = ctx.level(enchantment);
                let chance = if level == 0 {
                    *unenchanted
                } else {
                    base + increment * f64::from(level - 1)
                };
                self.rng.unit() < chance
            }
            Condition::MatchTool { test } => {
                self.tool(test, ctx.tool.as_deref(), &ctx.enchantments)
            }
            Condition::MatchBlock { blocks, state } => {
                let b = ctx.block.as_deref().ok_or("loot requires block context")?;
                (blocks.is_empty() || blocks.iter().any(|k| k == b))
                    && state.iter().all(|(k, v)| ctx.state.get(k) == Some(v))
            }
            Condition::TableBonus {
                enchantment,
                chances,
            } => {
                self.rng.unit() < chances[(ctx.level(enchantment) as usize).min(chances.len() - 1)]
            }
            Condition::OpenWater { required } => {
                ctx.open_water.ok_or("loot requires open water context")? == *required
            }
            Condition::EntityFlags { role, flags } => ctx
                .actors
                .get(role)
                .is_some_and(|a| flags.iter().all(|(k, v)| a.flags.get(k) == Some(v))),
            Condition::Mainhand { role, test } => ctx
                .actors
                .get(role)
                .is_some_and(|a| self.tool(test, a.mainhand.as_deref(), &a.enchantments)),
            Condition::EntityType { role, types } => ctx.actors.get(role).is_some_and(|a| {
                types.iter().any(|k| {
                    a.kind == *k || k.strip_prefix('#').is_some_and(|t| a.tags.contains(t))
                })
            }),
            Condition::VehicleType { role, types } => match &self.actor(role)?.vehicle {
                Vehicle::Unknown => return Err("loot requires known vehicle state".into()),
                Vehicle::OnFoot => false,
                Vehicle::Riding { kind, tags } => {
                    require(key(kind) && tags.iter().all(|tag| key(tag)), || {
                        "invalid vehicle runtime identity".into()
                    })?;
                    types.iter().any(|id| {
                        id.strip_prefix('#')
                            .map_or_else(|| id == kind, |tag| tags.contains(tag))
                    })
                }
            },
            Condition::KnownBaby { role, required } => {
                *self
                    .actor(role)?
                    .flags
                    .get("is_baby")
                    .ok_or("loot requires known actor age")?
                    == *required
            }
            Condition::RaidCaptain { role, required } => {
                self.actor(role)?
                    .raid_captain
                    .ok_or("loot requires known raid captain flag")?
                    == *required
            }
            Condition::SheepState {
                role,
                color,
                sheared,
            } => {
                self.actor(role)?
                    .sheep
                    .ok_or("loot requires known fleece and sheared state")?
                    == SheepState {
                        color: *color,
                        sheared: *sheared,
                    }
            }
            Condition::CubeSize { role, bounds } => {
                let size = self
                    .actor(role)?
                    .cube_size
                    .ok_or("loot requires known cube size")?;
                require(size > 0, || "invalid observed cube size".into())?;
                bounds.includes(f64::from(size))
            }
            Condition::DamageSource {
                tags,
                direct,
                source,
            } => {
                let seen = ctx
                    .damage
                    .as_ref()
                    .ok_or("loot requires explicit damage context")?;
                if !tags.is_empty() {
                    let observed = seen
                        .tags
                        .as_ref()
                        .ok_or("loot requires known damage tags")?;
                    require(observed.iter().all(|tag| key(tag)), || {
                        "invalid observed damage tag".into()
                    })?;
                    if !tags
                        .iter()
                        .all(|(id, wants)| observed.contains(id) == *wants)
                    {
                        return Ok(false);
                    }
                }
                Self::matches_damage_actor(direct, &seen.direct)?
                    && Self::matches_damage_actor(source, &seen.source)?
            }
            Condition::ObservedActorExists { role } => {
                match (
                    ctx.actors.contains_key(role),
                    ctx.absent_actors.contains(role),
                ) {
                    (true, false) => true,
                    (false, true) => false,
                    (true, true) => return Err("conflicting block actor observations".into()),
                    (false, false) => {
                        return Err("loot requires observed actor presence or absence".into());
                    }
                }
            }
            Condition::VerticalPlantHalf {
                offset,
                block,
                half,
            } => {
                match ctx
                    .neighbors_y
                    .get(offset)
                    .ok_or("loot requires observed vertical neighbour")?
                {
                    Neighbor::Air => false,
                    Neighbor::Block { kind, half: value } if kind == block => {
                        value.ok_or("loot requires observed neighbouring plant half")? == *half
                    }
                    Neighbor::Block { .. } => false,
                }
            }
            Condition::Biome { biomes } => {
                let k = ctx.biome.as_deref().ok_or("loot requires biome context")?;
                biomes.iter().any(|i| i == k)
            }
        })
    }
    fn matches_damage_actor(test: &Option<DamageActorTest>, observed: &DamageActor) -> Check<bool> {
        let Some(test) = test else {
            return Ok(true);
        };
        let actor = match observed {
            DamageActor::Unknown => {
                return Err("loot requires known direct/source damage actor".into());
            }
            DamageActor::Absent => return Ok(false),
            DamageActor::Present(actor) => actor,
        };
        require(
            key(&actor.kind) && actor.tags.iter().all(|tag| key(tag)),
            || "invalid observed damage actor".into(),
        )?;
        if !test.types.iter().any(|id| {
            id.strip_prefix('#')
                .map_or_else(|| id == &actor.kind, |tag| actor.tags.contains(tag))
        }) {
            return Ok(false);
        }
        if let Some(expected) = test.frog_variant {
            return Ok(actor.frog.ok_or("loot requires known frog variant")? == expected);
        }
        Ok(true)
    }
    fn pot_parts(&self) -> Check<&[String; 4]> {
        require(
            self.ctx.kind == ContextKind::Block
                && self.ctx.block.as_deref() == Some("minecraft:decorated_pot"),
            || "pot part operation requires a decorated pot block context".into(),
        )?;
        let parts = self
            .ctx
            .pot_parts
            .as_ref()
            .ok_or("loot requires four observed pot parts")?;
        require(
            parts.iter().all(|id| {
                self.rules.items.contains(id)
                    && (id == "minecraft:brick" || id.ends_with("_pottery_sherd"))
            }),
            || "unrecognised decorated pot part".into(),
        )?;
        Ok(parts)
    }
    fn actor(&self, role: &str) -> Check<&Actor> {
        self.ctx
            .actors
            .get(role)
            .ok_or_else(|| format!("loot requires actor {role}"))
    }
    fn tool(
        &self,
        test: &ToolTest,
        item: Option<&str>,
        enchantments: &BTreeMap<String, u8>,
    ) -> bool {
        let item_ok = test
            .items
            .as_ref()
            .is_none_or(|c| item.is_some_and(|i| self.rules.in_options(i, c)));
        item_ok
            && test
                .count
                .as_ref()
                .is_none_or(|n| n.includes(if item.is_some() { 1. } else { 0. }))
            && test.enchantments.as_ref().is_none_or(|all| {
                all.iter().all(|test| {
                    test.names.iter().any(|n| {
                        let named = |k: &str| {
                            enchantments
                                .get(k)
                                .is_some_and(|v| test.levels.includes(f64::from(*v)))
                        };
                        n.strip_prefix('#').map_or_else(
                            || named(n),
                            |t| {
                                self.rules
                                    .enchantment_tags
                                    .get(t)
                                    .is_some_and(|v| v.iter().any(|k| named(k)))
                            },
                        )
                    })
                })
            })
    }
    fn collect(&mut self, e: &'a Entry, select: &mut Vec<EntryChoice<'a>>) -> Check<bool> {
        self.spend()?;
        if !self.pass(&e.conditions)? {
            return Ok(false);
        }
        match e.kind {
            EntryKind::Alternatives => {
                for child in e.children.as_ref().unwrap() {
                    if self.collect(child, select)? {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            EntryKind::Group => {
                for child in e.children.as_ref().unwrap() {
                    self.collect(child, select)?;
                }
            }
            EntryKind::Sequence => {
                for child in e.children.as_ref().unwrap() {
                    if !self.collect(child, select)? {
                        return Ok(false);
                    }
                }
            }
            EntryKind::Tag if e.expand == Some(true) => {
                for item in &self.rules.item_tags[e.tag.as_ref().unwrap()] {
                    require(select.len() < 4096, || "too many loot candidates".into())?;
                    select.push((e, Some(item)));
                }
            }
            _ => select.push((e, None)),
        }
        Ok(true)
    }
    fn table(&mut self, t: &'a Table, depth: usize) -> Check<Vec<Product>> {
        self.spend()?;
        require(depth < MAX_DEPTH, || "loot table nesting limit".into())?;
        let mut output = Vec::new();
        for p in &t.pools {
            if !self.pass(&p.conditions)? {
                continue;
            }
            let rounds = p.rolls.value(&mut self.rng, true)?
                + (p.bonus_rolls.value(&mut self.rng, false)? * self.ctx.luck).floor();
            require(rounds <= 768., || "loot pool evaluation limit".into())?;
            for _ in 0..rounds.max(0.) as u32 {
                self.spend()?;
                let mut candidates = Vec::new();
                for e in &p.entries {
                    self.collect(e, &mut candidates)?;
                }
                let weight = |(e, _): &EntryChoice<'a>| {
                    (f64::from(e.weight.unwrap()) + f64::from(e.quality.unwrap()) * self.ctx.luck)
                        .floor()
                        .max(0.) as u64
                };
                let total = candidates.iter().map(&weight).sum();
                if total == 0 {
                    continue;
                }
                let mut target = if candidates.len() == 1 {
                    0
                } else {
                    self.rng.below(total)
                };
                for choice in candidates {
                    let w = weight(&choice);
                    if target >= w {
                        target -= w;
                        continue;
                    }
                    let (e, item) = choice;
                    let generated = match e.kind {
                        EntryKind::Empty => vec![],
                        EntryKind::Item => vec![Product::one(e.item.as_ref().unwrap())],
                        EntryKind::Sherds => self
                            .pot_parts()?
                            .iter()
                            .map(|id| Product::one(id))
                            .collect(),
                        EntryKind::Table => {
                            self.table(&self.rules.loot[e.table.as_ref().unwrap()], depth + 1)?
                        }
                        EntryKind::Tag => {
                            if let Some(i) = item {
                                vec![Product::one(i)]
                            } else {
                                self.rules.item_tags[e.tag.as_ref().unwrap()]
                                    .iter()
                                    .map(|q| Product::one(q))
                                    .collect()
                            }
                        }
                        _ => unreachable!("composite expanded before selection"),
                    };
                    require(output.len() + generated.len() <= 4096, || {
                        "too many loot products".into()
                    })?;
                    for mut born in generated {
                        self.apply(&e.functions, &mut born)?;
                        self.apply(&p.functions, &mut born)?;
                        self.apply(&t.functions, &mut born)?;
                        if born.count != 0 {
                            output.push(born);
                        }
                    }
                    break;
                }
            }
        }
        Ok(output)
    }
    fn apply(&mut self, functions: &[Action], p: &mut Product) -> Check<()> {
        for f in functions {
            self.spend()?;
            if !self.pass(f.when())? {
                continue;
            }
            let n = f64::from(p.count);
            match f {
                Action::SetCount { count, add, .. } => {
                    p.count = (count.value(&mut self.rng, true)? + if *add { n } else { 0. })
                        .clamp(0., 65535.) as u16
                }
                Action::LimitCount { bounds, .. } => {
                    p.count = n
                        .clamp(bounds.min.unwrap_or(0.), bounds.max.unwrap_or(65535.))
                        .clamp(0., 65535.) as u16
                }
                Action::ApplyBonus {
                    enchantment,
                    formula,
                    multiplier,
                    extra,
                    probability,
                    ..
                } => {
                    let level = self.ctx.level(enchantment);
                    let result = match formula {
                        Bonus::OreDrops => {
                            if level > 0 {
                                u32::from(p.count)
                                    * ((self.rng.below(u64::from(level) + 2) as u32)
                                        .saturating_sub(1)
                                        + 1)
                            } else {
                                p.count.into()
                            }
                        }
                        Bonus::UniformBonusCount => {
                            u32::from(p.count)
                                + self
                                    .rng
                                    .below(u64::from(multiplier.unwrap()) * u64::from(level) + 1)
                                    as u32
                        }
                        Bonus::BinomialWithBonusCount => {
                            u32::from(p.count)
                                + (0..level + extra.unwrap())
                                    .filter(|_| self.rng.unit() < probability.unwrap())
                                    .count() as u32
                        }
                    };
                    p.count = result.min(65535) as u16;
                }
                Action::EnchantedCountIncrease {
                    count,
                    enchantment,
                    limit,
                    ..
                } => {
                    let level = self.ctx.level(enchantment);
                    if level > 0 {
                        let r = (f64::from(level) * count.value(&mut self.rng, false)?).round();
                        p.count = (n + r).clamp(
                            0.,
                            if *limit == 0 {
                                65535.
                            } else {
                                f64::from(*limit)
                            },
                        ) as u16;
                    }
                }
                Action::ExplosionDecay { .. } => {
                    if let Some(radius) = self.ctx.explosion_radius {
                        require(p.count <= 4096, || "explosion roll count too high".into())?;
                        p.count = (0..p.count)
                            .filter(|_| self.rng.unit() <= 1. / radius)
                            .count() as u16;
                    }
                }
                Action::FurnaceSmelt { .. } => {
                    require(p.enchantments.is_none() && p.instrument.is_none(), || {
                        "unsupported smelting of fixed enchantment or instrument metadata".into()
                    })?;
                    let outputs = self
                        .rules
                        .recipes
                        .values()
                        .filter(|r| {
                            r.station == Station::Smelting
                                && r.ingredient
                                    .as_ref()
                                    .is_some_and(|c| self.rules.in_options(&p.item, c))
                        })
                        .map(|r| (&r.result.item, r.result.count))
                        .collect::<BTreeSet<_>>();
                    require(outputs.len() <= 1, || "ambiguous smelting output".into())?;
                    if let Some((id, num)) = outputs.first() {
                        p.item = id.to_string();
                        p.count = p.count.saturating_mul(*num);
                    }
                }
                Action::SetPotion { potion, .. } => p.potion = Some(potion.clone()),
                Action::CopyPotDecorations { .. } => {
                    require(p.item == "minecraft:decorated_pot", || {
                        "cannot attach pot parts to a different item".into()
                    })?;
                    p.pot_decorations = Some(self.pot_parts()?.clone());
                }
                Action::CopyStatuePose { block, .. } => {
                    require(self.ctx.kind == ContextKind::Block, || {
                        "statue pose modifier outside block context".into()
                    })?;
                    let observed = self
                        .ctx
                        .block
                        .as_ref()
                        .ok_or("loot requires observed statue block identity")?;
                    if observed == block {
                        require(p.item == *block, || "pose copy on a different item".into())?;
                        let v = self
                            .ctx
                            .state
                            .get("copper_golem_pose")
                            .ok_or("loot requires observed statue pose")?;
                        p.copper_pose = Some(match v.as_str() {
                            "standing" => StatuePose::Standing,
                            "sitting" => StatuePose::Sitting,
                            "running" => StatuePose::Running,
                            "star" => StatuePose::Star,
                            _ => return Err("unknown statue pose".into()),
                        });
                    }
                }
                Action::CopyHive { .. } => {
                    if let Some(bees) = special_blocks::hive(self.ctx, &p.item)? {
                        p.hive = Some(bees);
                    }
                }
                Action::CopyHoneyLevel { block, .. } => {
                    require(self.ctx.kind == ContextKind::Block, || {
                        "honey modifier outside block context".into()
                    })?;
                    let observed = self
                        .ctx
                        .block
                        .as_ref()
                        .ok_or("loot requires observed hive block identity")?;
                    if observed == block {
                        require(p.item == *block, || {
                            "honey level cannot be copied to another item".into()
                        })?;
                        let v = self
                            .ctx
                            .state
                            .get("honey_level")
                            .ok_or("loot requires observed honey level")?;
                        p.honey_level = Some(match v.as_str() {
                            "0" => 0,
                            "1" => 1,
                            "2" => 2,
                            "3" => 3,
                            "4" => 4,
                            "5" => 5,
                            _ => return Err("invalid observed honey level".into()),
                        });
                    }
                }
                Action::CopyHead { .. } => {
                    let (name, meta) = special_blocks::head(self.ctx, &p.item)?;
                    if let Some(name) = name {
                        p.custom_name = Some(name);
                    }
                    if let Some(meta) = meta {
                        p.head = Some(meta);
                    }
                }
                Action::CopyShulker { .. } => {
                    let (name, meta) = shulker::capture(self.rules, self.ctx, &p.item)?;
                    if let Some(name) = name {
                        p.custom_name = Some(name);
                    }
                    if let Some(meta) = meta {
                        p.shulker = Some(meta);
                    }
                }
                Action::CopyBanner { .. } => {
                    let (name, meta) = banner::capture(self.ctx, &p.item)?;
                    if let Some(name) = name {
                        p.custom_name = Some(name);
                    }
                    if let Some(meta) = meta {
                        p.banner = Some(meta);
                    }
                }
                Action::CopyBlockName { .. } => {
                    require(self.ctx.kind == ContextKind::Block, || {
                        "block name modifier outside block context".into()
                    })?;
                    if let Some(name) = banner::observed_literal(&self.ctx.block_name)? {
                        p.custom_name = Some(name.to_owned());
                    }
                }
                Action::SetOminousBottleAmplifier { amplifier, .. } => {
                    require(p.item == "minecraft:ominous_bottle", || {
                        "bottle modifier on a non-bottle item".into()
                    })?;
                    let n = amplifier.value(&mut self.rng, true)?;
                    require((0. ..=4.).contains(&n), || {
                        "bottle amplifier is out of range".into()
                    })?;
                    p.ominous_amplifier = Some(n as u8);
                }
                Action::SetFixedEnchantments { levels, add, .. } => {
                    if p.item == "minecraft:book" && !p.is_plain() {
                        return Err("unsupported transformation of a rich input book".into());
                    }
                    let fixed = fixed_enchant::fixed(
                        &p.item,
                        p.count,
                        p.enchantments.as_ref(),
                        levels,
                        *add,
                        &self.rules.enchantment_limits,
                    )?;
                    require(self.rules.items.contains(&fixed.item), || {
                        "fixed enchantment produced an unregistered replacement item".into()
                    })?;
                    p.item = fixed.item;
                    p.enchantments = Some(fixed.component);
                }
                Action::SelectInstrument { options, .. } => {
                    require(
                        self.ctx.kind == ContextKind::Container && p.is_plain(),
                        || "unsupported instrument context or prior component".into(),
                    )?;
                    p.instrument = Some(choose_instrument::pick(
                        &p.item,
                        p.count,
                        options,
                        &self.rules.instrument_ids,
                        |n| self.rng.below(n),
                    )?);
                }
                Action::SetDamage { damage, add, .. } => {
                    let fraction = damage.value(&mut self.rng, false)?;
                    p.remaining_fraction = Some(
                        (fraction
                            + if *add {
                                p.remaining_fraction.unwrap_or(1.)
                            } else {
                                0.
                            })
                        .clamp(0., 1.),
                    );
                }
            }
        }
        Ok(())
    }
}
