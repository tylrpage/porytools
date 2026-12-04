// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { cardFile, testSentence } from './sheet.ts'

const abra = `// Abra (MEG-54), Teleportation Attack {P}, 10: "Switch this Pokémon with 1 of your Benched
// Pokémon."
// An attack is legal whatever its effect does.

card! {
    name: "Abra",
    print: "MEG-54",
    review: Draft,
    attack "Teleportation Attack": switch_active(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;

    fn deck() -> Contents {
        vec![]
    }

    #[test]
    fn teleportation_attack_does_10_then_switches_abra_with_your_benched_pokemon() {
        let s = 1;
    }

    #[test]
    #[ignore = "later"]
    fn with_an_empty_bench_it_still_does_its_damage() {}
}
`

describe('cardFile', () => {
  it("reads a card file's print, review, comment, effect and tests", () => {
    expect(cardFile(abra)).toEqual({
      print: 'MEG-54',
      review: 'Draft',
      comment:
        'Abra (MEG-54), Teleportation Attack {P}, 10: "Switch this Pokémon with 1 of your Benched\nPokémon."\nAn attack is legal whatever its effect does.',
      effect:
        'card! {\n    name: "Abra",\n    print: "MEG-54",\n    review: Draft,\n    attack "Teleportation Attack": switch_active(),\n}',
      tests: [
        'teleportation_attack_does_10_then_switches_abra_with_your_benched_pokemon',
        'with_an_empty_bench_it_still_does_its_damage',
      ],
    })
  })

  it('is nothing for a file with no card! block (a set’s mod.rs)', () => {
    expect(cardFile('//! 30C: the card files.\n\npub(super) mod switch;\n')).toBeUndefined()
  })
})

describe('testSentence', () => {
  it("reads a test's name as a sentence", () => {
    expect(testSentence('nest_ball_benches_a_basic')).toBe('Nest ball benches a basic.')
  })
})
