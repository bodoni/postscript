use std::collections::{BTreeMap, BTreeSet};

use crate::Result;
use crate::compact1::character_set::{self, range};
use crate::compact1::encoding;
use crate::compact1::font_set::character_id_keyed;
use crate::compact1::font_set::{Record, Table};
use crate::compact1::index::STANDARD_STRING_COUNT;
use crate::compact1::{CharacterSet, Encoding, GlyphID, Number, Operations, Operator, StringID};

// The character string drawing nothing.
const ENDCHAR: u8 = 14;

// The operators of the top and font dictionaries whose operands are string identifiers, which are
// the first two in the case of ROS and the only one otherwise.
const STRING_OPERATORS: [Operator; 10] = [
    Operator::Version,
    Operator::Notice,
    Operator::Copyright,
    Operator::FullName,
    Operator::FamilyName,
    Operator::Weight,
    Operator::PostScript,
    Operator::BaseFontName,
    Operator::ROS,
    Operator::FontName,
];

impl Table {
    /// Remap glyphs given pairs of original and new identifiers, which are to increase together,
    /// and return whether any glyph remains.
    ///
    /// Glyphs absent from the pairs are dropped. Each glyph kept takes its character string, its
    /// entry in the character set, and its font dictionary to its new identifier, and the
    /// identifiers that no glyph is mapped to get an empty character string, the string identifier
    /// zero, and the first font dictionary kept. Custom encodings are remapped likewise unless the
    /// identifiers are kept. The font dictionaries that no glyph kept refers to are dropped
    /// together with their private dictionaries and local subroutines. The strings that nothing
    /// refers to anymore are dropped, and the rest are renumbered in their order. The global
    /// subroutines stay as they are. Only font sets with a single font are supported.
    pub fn remap<T: IntoIterator<Item = (GlyphID, GlyphID)>>(&mut self, pairs: T) -> Result<bool> {
        let mut pairs = pairs.into_iter().collect::<Vec<_>>();
        pairs.sort();
        if pairs
            .windows(2)
            .any(|pair| pair[0].0 == pair[1].0 || pair[0].1 >= pair[1].1)
        {
            raise!("found a glyph mapping whose identifiers do not increase together");
        }
        if self.character_strings.len() != 1
            || self.character_sets.len() != 1
            || self.encodings.len() != 1
            || self.records.len() != 1
        {
            raise!("found a font set with a number of fonts other than one");
        }
        let identity = pairs.iter().all(|(one, other)| one == other);
        let count = pairs
            .iter()
            .map(|(_, glyph_id)| *glyph_id as usize + 1)
            .max()
            .unwrap_or(0);
        let original_count = self.character_strings[0].data.len();

        let strings = std::mem::take(&mut self.character_strings[0].0.data);
        let mut data = vec![vec![ENDCHAR]; count];
        for (glyph_id, other_glyph_id) in pairs.iter().copied() {
            match strings.get(glyph_id as usize) {
                Some(value) => data[other_glyph_id as usize] = value.clone(),
                _ => raise!("found no character string to remap ({glyph_id})"),
            }
        }
        let index = &mut self.character_strings[0].0;
        index.object_count = count as u16;
        index.offsets = vec![];
        index.data = data;

        // The predefined expert character sets, whose string identifiers are not available, stay
        // as they are if the identifiers are kept.
        let expert = matches!(
            self.character_sets[0],
            CharacterSet::Expert | CharacterSet::ExpertSubset,
        );
        if !(expert && identity && count <= original_count) {
            let string_ids = string_ids(&self.character_sets[0], original_count)?;
            let mut values = vec![0; count];
            for (glyph_id, other_glyph_id) in pairs.iter().copied() {
                values[other_glyph_id as usize] = string_ids[glyph_id as usize];
            }
            self.character_sets[0] = character_set(&values);
        }
        if !identity {
            self.encodings[0] = remap_encoding(&self.encodings[0], &pairs)?;
        }
        if let Record::CharacterIDKeyed(record) = &mut self.records[0] {
            remap_dictionaries(record, &pairs, original_count, count)?;
        }
        prune_strings(self)?;
        Ok(count > 0)
    }
}

// Return the character set of string identifiers indexed by glyph, in the most compact format.
fn character_set(string_ids: &[StringID]) -> CharacterSet {
    let rest = string_ids.get(1..).unwrap_or_default();
    let mut runs: Vec<(StringID, usize)> = vec![];
    for string_id in rest.iter().copied() {
        match runs.last_mut() {
            Some((first, count)) if first.checked_add(*count as u16) == Some(string_id) => {
                *count += 1;
            }
            _ => runs.push((string_id, 1)),
        }
    }
    let size0 = 2 * rest.len();
    let ranges1 = runs
        .iter()
        .map(|(_, count)| count.div_ceil(256))
        .sum::<usize>();
    let ranges2 = runs
        .iter()
        .map(|(_, count)| count.div_ceil(65536))
        .sum::<usize>();
    if size0 <= 3 * ranges1 && size0 <= 4 * ranges2 {
        return CharacterSet::Format0(character_set::Format0 {
            format: 0,
            string_ids: rest.to_vec(),
        });
    }
    if 3 * ranges1 <= 4 * ranges2 {
        let mut ranges = vec![];
        for (first, count) in runs {
            for start in (0..count).step_by(256) {
                ranges.push(range::Format1 {
                    first_string_id: first + start as u16,
                    left_count: ((count - start).min(256) - 1) as u8,
                });
            }
        }
        CharacterSet::Format1(character_set::Format1 { format: 1, ranges })
    } else {
        let mut ranges = vec![];
        for (first, count) in runs {
            for start in (0..count).step_by(65536) {
                ranges.push(range::Format2 {
                    first_string_id: first + start as u16,
                    left_count: ((count - start).min(65536) - 1) as u16,
                });
            }
        }
        CharacterSet::Format2(character_set::Format2 { format: 2, ranges })
    }
}

// Keep the values at the given indices.
fn keep<T>(values: Vec<T>, indices: &BTreeSet<u8>) -> Vec<T> {
    values
        .into_iter()
        .enumerate()
        .filter(|(index, _)| indices.contains(&(*index as u8)))
        .map(|(_, value)| value)
        .collect()
}

// Keep only the custom strings referred to, renumbered in their order.
fn prune_strings(table: &mut Table) -> Result<()> {
    // The character sets of fonts keyed by character identifiers hold those identifiers, and the
    // predefined ones refer to standard strings only.
    let mut glyph_string_ids = match (&table.records[0], &table.character_sets[0]) {
        (
            Record::CharacterNameKeyed(_),
            CharacterSet::Format0(_) | CharacterSet::Format1(_) | CharacterSet::Format2(_),
        ) => {
            let count = table.character_strings[0].data.len();
            Some(string_ids(&table.character_sets[0], count)?)
        }
        _ => None,
    };
    let mut kept = BTreeSet::new();
    visit_string_ids(
        table,
        glyph_string_ids.as_deref_mut().unwrap_or_default(),
        &mut |value| {
            kept.insert(*value);
        },
    )?;
    let kept = kept
        .into_iter()
        .filter(|value| *value as usize >= STANDARD_STRING_COUNT)
        .collect::<Vec<_>>();
    let index = &mut table.strings.0;
    if let Some(value) = kept.last()
        && *value as usize >= STANDARD_STRING_COUNT + index.data.len()
    {
        raise!("found a reference to a string that does not exist ({value})");
    }
    let numbers = kept
        .iter()
        .copied()
        .zip(STANDARD_STRING_COUNT as StringID..)
        .collect::<BTreeMap<_, _>>();
    let mut data = std::mem::take(&mut index.data);
    index.data = kept
        .iter()
        .map(|value| std::mem::take(&mut data[*value as usize - STANDARD_STRING_COUNT]))
        .collect();
    index.object_count = index.data.len() as u16;
    index.offsets = vec![];
    visit_string_ids(
        table,
        glyph_string_ids.as_deref_mut().unwrap_or_default(),
        &mut |value| {
            if let Some(other) = numbers.get(value) {
                *value = *other;
            }
        },
    )?;
    if let Some(values) = glyph_string_ids {
        table.character_sets[0] = character_set(&values);
    }
    Ok(())
}

// Remap the glyph-to-dictionary encoding, in format 3, or in format 0 if it is smaller, and keep
// only the font dictionaries that the glyphs kept refer to, together with their private
// dictionaries and local subroutines, renumbered in their order. The identifiers that no glyph is
// mapped to refer to the first dictionary kept.
fn remap_dictionaries(
    record: &mut character_id_keyed::Record,
    pairs: &[(GlyphID, GlyphID)],
    original_count: usize,
    count: usize,
) -> Result<()> {
    let dictionary_ids = match &record.encoding {
        character_id_keyed::encoding::Record::Format0(value) => value.dictionary_ids.clone(),
        character_id_keyed::encoding::Record::Format3(value) => {
            let mut values = vec![0; original_count];
            for (index, range) in value.ranges.iter().enumerate() {
                let end = value
                    .ranges
                    .get(index + 1)
                    .map(|range| range.first_glyph_id)
                    .unwrap_or(value.glyph_count) as usize;
                for value in values
                    .iter_mut()
                    .take(end.min(original_count))
                    .skip(range.first_glyph_id as usize)
                {
                    *value = range.dictionary_id;
                }
            }
            values
        }
    };
    let mut values = vec![None; count];
    for (glyph_id, other_glyph_id) in pairs.iter().copied() {
        match dictionary_ids.get(glyph_id as usize) {
            Some(value) => values[other_glyph_id as usize] = Some(*value),
            _ => raise!("found no font dictionary to remap ({glyph_id})"),
        }
    }
    let kept = values.iter().flatten().copied().collect::<BTreeSet<_>>();
    if kept
        .iter()
        .any(|index| *index as usize >= record.dictionaries.len())
    {
        raise!("found a reference to a font dictionary that does not exist");
    }
    let numbers = kept.iter().copied().zip(0u8..).collect::<BTreeMap<_, _>>();
    let values = values
        .into_iter()
        .map(|value| value.map(|value| numbers[&value]).unwrap_or(0))
        .collect::<Vec<_>>();
    record.operations = keep(std::mem::take(&mut record.operations), &kept);
    record.dictionaries = keep(std::mem::take(&mut record.dictionaries), &kept);

    let mut ranges: Vec<character_id_keyed::range::Record> = vec![];
    for (glyph_id, dictionary_id) in values.iter().copied().enumerate() {
        if ranges.last().map(|range| range.dictionary_id) != Some(dictionary_id) {
            ranges.push(character_id_keyed::range::Record {
                first_glyph_id: glyph_id as GlyphID,
                dictionary_id,
            });
        }
    }
    record.encoding = if 3 * ranges.len() + 4 <= values.len() {
        character_id_keyed::encoding::Record::Format3(character_id_keyed::encoding::Format3 {
            format: 3,
            range_count: ranges.len() as u16,
            ranges,
            glyph_count: count as u16,
        })
    } else {
        character_id_keyed::encoding::Record::Format0(character_id_keyed::encoding::Format0 {
            format: 0,
            dictionary_ids: values,
        })
    };
    Ok(())
}

// Return the codes of the glyphs of a custom encoding remapped, which stays as it is otherwise.
fn remap_encoding(value: &Encoding, pairs: &[(GlyphID, GlyphID)]) -> Result<Encoding> {
    // The codes are given to the glyphs starting from glyph one in order.
    let (codes, supplements) = match value {
        Encoding::Standard | Encoding::Expert => return Ok(value.clone()),
        Encoding::Format0(value) => (value.codes.clone(), &value.supplements),
        Encoding::Format1(value) => (
            value
                .ranges
                .iter()
                .flat_map(|range| (0..=range.left_count).map(move |index| range.first_code + index))
                .collect(),
            &value.supplements,
        ),
    };
    let mut values = vec![];
    for (glyph_id, other_glyph_id) in pairs.iter().copied() {
        let Some(code) = (glyph_id as usize)
            .checked_sub(1)
            .and_then(|index| codes.get(index))
        else {
            continue;
        };
        if other_glyph_id as usize != values.len() + 1 {
            raise!("found a custom encoding that cannot be remapped with gaps");
        }
        values.push(*code);
    }
    Ok(Encoding::Format0(encoding::Format0 {
        format: 0,
        code_count: values.len() as u8,
        codes: values,
        supplements: supplements.clone(),
    }))
}

// Return the string identifiers of the glyphs of a character set.
fn string_ids(value: &CharacterSet, count: usize) -> Result<Vec<StringID>> {
    let mut values = Vec::with_capacity(count);
    values.push(0);
    match value {
        // The string identifiers of the ISO Adobe character set are the glyph identifiers.
        CharacterSet::ISOAdobe => values.extend((1..count).map(|glyph_id| glyph_id as StringID)),
        CharacterSet::Expert | CharacterSet::ExpertSubset => {
            raise!("found a predefined expert character set, which cannot be remapped")
        }
        CharacterSet::Format0(value) => values.extend(value.string_ids.iter().copied()),
        CharacterSet::Format1(value) => {
            for range in value.ranges.iter() {
                values.extend(
                    (0..=range.left_count as u16).map(|index| range.first_string_id + index),
                );
            }
        }
        CharacterSet::Format2(value) => {
            for range in value.ranges.iter() {
                values.extend((0..=range.left_count).map(|index| range.first_string_id + index));
            }
        }
    }
    values.resize(count, 0);
    Ok(values)
}

// Visit the string identifiers of the operations.
fn visit_operations(
    operations: &mut Operations,
    function: &mut dyn FnMut(&mut StringID),
) -> Result<()> {
    for operator in STRING_OPERATORS {
        if !operations.contains_key(&operator) {
            continue;
        }
        let mut operands = operations.get(operator).unwrap_or_default().to_vec();
        let count = if operator == Operator::ROS { 2 } else { 1 };
        for operand in operands.iter_mut().take(count) {
            let mut value: StringID = (*operand).try_into()?;
            function(&mut value);
            *operand = Number::Integer(value as i32);
        }
        operations.insert(operator, operands);
    }
    Ok(())
}

// Visit the string identifiers of the glyphs given, the dictionaries, and the encoding.
fn visit_string_ids(
    table: &mut Table,
    glyph_string_ids: &mut [StringID],
    function: &mut dyn FnMut(&mut StringID),
) -> Result<()> {
    glyph_string_ids.iter_mut().for_each(&mut *function);
    for operations in table.operations.iter_mut() {
        visit_operations(operations, function)?;
    }
    if let Record::CharacterIDKeyed(record) = &mut table.records[0] {
        function(&mut record.registry);
        function(&mut record.ordering);
        for operations in record.operations.iter_mut() {
            visit_operations(operations, function)?;
        }
    }
    let supplements = match &mut table.encodings[0] {
        Encoding::Format0(value) => &mut value.supplements,
        Encoding::Format1(value) => &mut value.supplements,
        _ => return Ok(()),
    };
    for supplement in supplements.iter_mut() {
        function(&mut supplement.string_id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{character_set, remap_encoding};
    use crate::compact1::{CharacterSet, Encoding, encoding};

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    #[test]
    fn character_sets() {
        match character_set(&[0, 1, 3]) {
            CharacterSet::Format0(value) => assert_eq!(value.string_ids, [1, 3]),
            _ => unreachable!(),
        }
        match character_set(&[0, 5, 6, 7, 100]) {
            CharacterSet::Format1(value) => assert_eq!(
                value
                    .ranges
                    .iter()
                    .map(|range| (range.first_string_id, range.left_count))
                    .collect::<Vec<_>>(),
                [(5, 2), (100, 0)],
            ),
            _ => unreachable!(),
        }
        match character_set(&(0..600).collect::<Vec<_>>()) {
            CharacterSet::Format2(value) => {
                assert_eq!(value.ranges.len(), 1);
                assert_eq!(value.ranges[0].left_count, 598);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn encodings() {
        // Glyphs one to three are encoded, and glyph one is dropped.
        let value = Encoding::Format0(encoding::Format0 {
            format: 0,
            code_count: 3,
            codes: vec![65, 66, 67],
            supplements: vec![],
        });
        match ok!(remap_encoding(&value, &[(0, 0), (2, 1), (3, 2)])) {
            Encoding::Format0(value) => assert_eq!(value.codes, [66, 67]),
            _ => unreachable!(),
        }
        // Gaps among the glyphs encoded cannot be expressed.
        assert!(remap_encoding(&value, &[(0, 0), (2, 2)]).is_err());
        // The predefined encodings stay.
        assert!(matches!(
            ok!(remap_encoding(&Encoding::Standard, &[(0, 0), (2, 1)])),
            Encoding::Standard,
        ));
    }
}
