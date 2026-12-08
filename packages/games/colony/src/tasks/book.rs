//! The colony's recipes as the minds weigh them, worked out once while
//! the recipes are the same (D-240): which make each kind, what each role
//! takes, how many of each kind the colony keeps, and how the kinds each
//! takes are numbered, to work out quickly each tick what can be come by.

use super::*;

/// The recipes, kept with all worked out of them alone.
#[derive(Default)]
pub(crate) struct Book {
    /// Those that make, those that take apart, and those that mend, each
    /// in the order of the column (D-142, D-163).
    pub(crate) recipes: Vec<Recipe>,
    pub(crate) taking: Vec<Recipe>,
    pub(crate) mending: Vec<Recipe>,
    /// The recipes making each kind, by their place in `recipes`.
    pub(crate) made_by: BTreeMap<u32, Vec<usize>>,
    /// Each role with the workshop its work is done at, and a
    /// woodcutter's felling (D-137, D-153).
    pub(crate) suits: BTreeSet<(u32, u32)>,
    /// What the work of each role could take (D-141).
    pub(crate) role_takes: BTreeMap<u32, BTreeSet<u32>>,
    /// The most of each kind kept stocked (D-163).
    pub(crate) stocked: BTreeMap<u32, u32>,
    /// Each kind the recipes name, numbered from 0, and each recipe's
    /// kind and makings by those numbers.
    kinds: Vec<u32>,
    makes: Vec<usize>,
    makings: Vec<Vec<(usize, u32)>>,
}

impl Book {
    /// The book of the recipes whose words are `values`.
    pub(crate) fn of(values: &[u32]) -> Self {
        let (taking, recipes): (Vec<Recipe>, Vec<Recipe>) = values
            .chunks(Recipe::WORDS)
            .map(Recipe::read)
            .partition(|recipe| recipe.apart);
        let (recipes, mending): (Vec<Recipe>, Vec<Recipe>) =
            recipes.into_iter().partition(|recipe| !recipe.mends);
        let mut made_by: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (at, recipe) in recipes.iter().enumerate() {
            made_by.entry(recipe.makes).or_default().push(at);
        }
        let suits = recipes
            .iter()
            .map(|recipe| (recipe.role, recipe.at))
            .chain([(roles::WOODCUTTER, FELLING)])
            .collect();
        let mut role_takes: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for recipe in &recipes {
            role_takes
                .entry(recipe.role)
                .or_default()
                .extend(makings(recipe).into_iter().map(|(kind, _)| kind));
        }
        let mut stocked: BTreeMap<u32, u32> = BTreeMap::new();
        for recipe in recipes.iter().filter(|recipe| recipe.most > 0) {
            let most = stocked.entry(recipe.makes).or_insert(0);
            *most = (*most).max(recipe.most);
        }
        let kinds: Vec<u32> = recipes
            .iter()
            .flat_map(|recipe| {
                makings(recipe)
                    .into_iter()
                    .map(|(kind, _)| kind)
                    .chain([recipe.makes])
            })
            .collect::<BTreeSet<u32>>()
            .into_iter()
            .collect();
        let number = |kind: u32| kinds.binary_search(&kind).unwrap_or(0);
        let makes = recipes.iter().map(|recipe| number(recipe.makes)).collect();
        let makings = recipes
            .iter()
            .map(|recipe| {
                makings(recipe)
                    .into_iter()
                    .map(|(kind, count)| (number(kind), count))
                    .collect()
            })
            .collect();
        Self {
            recipes,
            taking,
            mending,
            made_by,
            suits,
            role_takes,
            stocked,
            kinds,
            makes,
            makings,
        }
    }

    /// Whether the colony keeps more of `kind` than its most, `stored`
    /// in its stores and `lying` about, of each kind, all told: or keeps
    /// none stocked (D-163).
    pub(crate) fn past_stock(
        &self,
        kind: u32,
        stored: &BTreeMap<u32, u32>,
        lying: &BTreeMap<u32, u32>,
    ) -> bool {
        self.stocked.get(&kind).is_none_or(|&most| {
            let stored = stored.get(&kind).copied().unwrap_or(0);
            let lying = lying.get(&kind).copied().unwrap_or(0);
            stored.saturating_add(lying) > most
        })
    }

    /// How many makings away each kind is that the recipes of the
    /// workshops `built` could make (D-172): a recipe whose makings there
    /// are enough of, as `have` counts them, or could be made, one more
    /// than those; each kind the first number any recipe of it comes to.
    pub(crate) fn steps(
        &self,
        built: impl Fn(u32) -> bool,
        have: &BTreeMap<u32, u32>,
    ) -> BTreeMap<u32, u32> {
        let had: Vec<u32> = self
            .kinds
            .iter()
            .map(|kind| have.get(kind).copied().unwrap_or(0))
            .collect();
        let mut made: Vec<u32> = vec![0; self.kinds.len()];
        let mut open: Vec<usize> = (0..self.recipes.len())
            .filter(|&at| built(self.recipes[at].at))
            .collect();
        for step in 1.. {
            let ready = |&(kind, count): &(usize, u32)| had[kind] >= count || made[kind] > 0;
            let more: Vec<usize> = open
                .iter()
                .filter(|&&at| made[self.makes[at]] == 0 && self.makings[at].iter().all(ready))
                .map(|&at| self.makes[at])
                .collect();
            if more.is_empty() {
                break;
            }
            for kind in more {
                made[kind] = step;
            }
            open.retain(|&at| made[self.makes[at]] == 0);
        }
        self.kinds
            .iter()
            .zip(made)
            .filter(|&(_, step)| step > 0)
            .map(|(&kind, step)| (kind, step))
            .collect()
    }

    /// Adds to `obtainable` what the recipes of the workshops `built`
    /// make of what it holds, in turn, until they make nothing more
    /// (D-137).
    pub(crate) fn come_by(&self, built: impl Fn(u32) -> bool, obtainable: &mut BTreeSet<u32>) {
        let mut have: Vec<bool> = self
            .kinds
            .iter()
            .map(|kind| obtainable.contains(kind))
            .collect();
        let mut open: Vec<usize> = (0..self.recipes.len())
            .filter(|&at| built(self.recipes[at].at) && !have[self.makes[at]])
            .collect();
        loop {
            let more: Vec<usize> = open
                .iter()
                .filter(|&&at| self.makings[at].iter().all(|&(kind, _)| have[kind]))
                .map(|&at| self.makes[at])
                .collect();
            if more.is_empty() {
                break;
            }
            for kind in more {
                have[kind] = true;
            }
            open.retain(|&at| !have[self.makes[at]]);
        }
        obtainable.extend(
            self.kinds
                .iter()
                .zip(have)
                .filter(|&(_, had)| had)
                .map(|(&kind, _)| kind),
        );
    }
}

/// The book kept for a world, and the words it was read from.
#[derive(Default)]
pub(crate) struct Kept {
    read_from: Vec<u32>,
    book: Arc<Book>,
}

/// The books `think` and `tasks` keep between ticks, for each world.
static BOOKS: antwika_abi::kernel::Memo<Kept> = antwika_abi::kernel::Memo::new();

/// The book of the recipes in `column`, kept while its words are the
/// same, to the word (D-240).
pub(crate) fn book(lineage: u64, column: ColumnRef<'_>) -> Arc<Book> {
    let kept = BOOKS.with(lineage, |kept| {
        (kept.read_from == column.values).then(|| Arc::clone(&kept.book))
    });
    kept.unwrap_or_else(|| {
        let book = Arc::new(Book::of(column.values));
        BOOKS.with(lineage, |kept| {
            kept.read_from = column.values.to_vec();
            kept.book = Arc::clone(&book);
        });
        book
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(number: u32, at: u32, takes: &[(u32, u32)], makes: u32) -> Recipe {
        let making = |at: usize| takes.get(at).copied().unwrap_or((0, 0));
        Recipe {
            number,
            at,
            takes: making(0).0,
            count: making(0).1,
            takes2: making(1).0,
            count2: making(1).1,
            takes3: making(2).0,
            count3: making(2).1,
            makes,
            yields: 1,
            ..Recipe::default()
        }
    }

    fn words(recipes: &[Recipe]) -> Vec<u32> {
        recipes.iter().flat_map(Recipe::to_words).collect()
    }

    /// The steps worked out as the minds did before (D-172), every
    /// recipe asked again at each step.
    fn steps_plainly(
        recipes: &[Recipe],
        built: impl Fn(u32) -> bool,
        have: &BTreeMap<u32, u32>,
    ) -> BTreeMap<u32, u32> {
        let mut made_in: BTreeMap<u32, u32> = BTreeMap::new();
        for step in 1.. {
            let ready = |(kind, count): &(u32, u32)| {
                have.get(kind).is_some_and(|have| have >= count) || made_in.contains_key(kind)
            };
            let more: Vec<u32> = recipes
                .iter()
                .filter(|recipe| {
                    !made_in.contains_key(&recipe.makes)
                        && built(recipe.at)
                        && makings(recipe).iter().all(ready)
                })
                .map(|recipe| recipe.makes)
                .collect();
            if more.is_empty() {
                break;
            }
            made_in.extend(more.into_iter().map(|kind| (kind, step)));
        }
        made_in
    }

    #[test]
    fn the_steps_to_a_kind_are_those_asking_every_recipe_at_each_step() {
        // Ore to bars, bars and wood to tools, tools to a chest; a second
        // way to bars from twice the ore; a recipe at a workshop not built.
        let recipes = [
            recipe(1, 1, &[(10, 2)], 20),
            recipe(2, 2, &[(20, 1), (30, 1)], 40),
            recipe(3, 2, &[(40, 3)], 50),
            recipe(4, 1, &[(10, 4)], 20),
            recipe(5, 9, &[(10, 1)], 60),
            recipe(6, 1, &[(50, 1), (60, 1)], 70),
        ];
        let book = Book::of(&words(&recipes));
        let built = |at: u32| at != 9;
        for have in [
            BTreeMap::from([(10, 2), (30, 1)]),
            BTreeMap::from([(10, 1), (30, 5), (40, 3)]),
            BTreeMap::from([(20, 1)]),
            BTreeMap::new(),
        ] {
            assert_eq!(
                book.steps(built, &have),
                steps_plainly(&recipes, built, &have),
                "with {have:?}"
            );
        }
        assert_eq!(
            book.steps(built, &BTreeMap::from([(10, 2), (30, 1)])),
            BTreeMap::from([(20, 1), (40, 2), (50, 3)])
        );
    }

    #[test]
    fn a_kind_is_past_its_stock_with_more_stored_and_lying_than_its_most() {
        let mut kept = recipe(1, 1, &[(10, 1)], 20);
        kept.most = 4;
        let book = Book::of(&words(&[kept]));
        let (stored, lying) = (BTreeMap::from([(20, 3)]), BTreeMap::from([(20, 1)]));
        assert!(!book.past_stock(20, &stored, &lying), "four, its most");
        let lying = BTreeMap::from([(20, 2)]);
        assert!(book.past_stock(20, &stored, &lying), "five");
        assert!(book.past_stock(30, &stored, &lying), "a kind not stocked");
    }

    #[test]
    fn what_can_be_come_by_grows_until_nothing_more_is_made() {
        let recipes = [
            recipe(1, 1, &[(40, 1)], 50),
            recipe(2, 1, &[(20, 1), (30, 1)], 40),
            recipe(3, 1, &[(10, 1)], 20),
            recipe(4, 9, &[(10, 1)], 60),
            recipe(5, 1, &[(70, 1)], 80),
        ];
        let book = Book::of(&words(&recipes));
        let mut obtainable = BTreeSet::from([10, 30, 99]);
        book.come_by(|at| at != 9, &mut obtainable);
        assert_eq!(obtainable, BTreeSet::from([10, 20, 30, 40, 50, 99]));
    }

    #[test]
    fn a_book_is_kept_while_its_words_are_the_same() {
        let recipes = [recipe(1, 1, &[(10, 2)], 20)];
        let values = words(&recipes);
        let column = |values| ColumnRef {
            words: u32::try_from(Recipe::WORDS).unwrap_or(0),
            slots: &[],
            values,
            sparse: &[],
        };
        let first = book(u64::MAX - 7, column(&values));
        assert!(Arc::ptr_eq(&first, &book(u64::MAX - 7, column(&values))));
        let other = words(&[recipe(1, 1, &[(10, 3)], 20)]);
        let changed = book(u64::MAX - 7, column(&other));
        assert!(!Arc::ptr_eq(&first, &changed));
        assert_eq!(changed.recipes[0].count, 3);
    }
}
