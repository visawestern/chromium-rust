//! `DisjointAllocationPool` и `AddressRegion` (`wasm-code-manager.h/.cc`,
//! `address-region.h`) эталона R0: пул непересекающихся регионов.
//!
//! Вход: регион или его размер.
//! Выход: выделенный регион (пустой при неудаче), объединённый регион.
//! Зависимости: стандартная `BTreeSet`.
//! Побочные эффекты: Merge/Allocate меняют набор регионов.
//! `std::set` с компаратором по началу моделируется `BTreeSet` с Ord по
//! (начало, размер): регионы не пересекаются, поэтому начало уникально.
//! Безопасности: unsafe нет.

use std::collections::BTreeSet;

/// Регион адресного пространства (AddressRegion эталона).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct AddressRegion {
    /// Начало.
    pub begin: usize,
    /// Размер.
    pub size: usize,
}

impl AddressRegion {
    /// Регион из начала и размера.
    pub const fn new(begin: usize, size: usize) -> Self {
        Self { begin, size }
    }

    /// Конец региона; переполнение оборачивается как unsigned в эталоне.
    pub const fn end(&self) -> usize {
        self.begin.wrapping_add(self.size)
    }

    /// Пуст ли регион.
    pub const fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Содержит ли адрес (contains(Address) эталона).
    ///
    /// Вход: адрес. Выход: true внутри региона. Зависимости: поля региона.
    /// Побочных эффектов нет.
    pub const fn contains_address(&self, address: usize) -> bool {
        address.wrapping_sub(self.begin) < self.size
    }

    /// Содержит ли диапазон (contains(Address, size) эталона).
    ///
    /// Вход: адрес и размер. Выход: true для диапазона внутри региона.
    /// Зависимости: поля региона. Побочных эффектов нет.
    pub const fn contains_range(&self, address: usize, size: usize) -> bool {
        let offset = address.wrapping_sub(self.begin);
        offset < self.size && offset.wrapping_add(size) <= self.size
    }

    /// Содержит ли регион (contains(AddressRegion) эталона).
    ///
    /// Вход: регион. Выход: true для региона внутри. Зависимости:
    /// [`contains_range`](Self::contains_range). Побочных эффектов нет.
    pub const fn contains_region(&self, region: AddressRegion) -> bool {
        self.contains_range(region.begin, region.size)
    }

    /// Пересечение с другим регионом (GetOverlap эталона).
    pub const fn overlap(&self, other: Self) -> Self {
        let overlap_start = if self.begin > other.begin {
            self.begin
        } else {
            other.begin
        };
        let self_end = self.end();
        let other_end = other.end();
        let min_end = if self_end < other_end {
            self_end
        } else {
            other_end
        };
        let overlap_end = if overlap_start > min_end {
            overlap_start
        } else {
            min_end
        };
        Self {
            begin: overlap_start,
            size: overlap_end - overlap_start,
        }
    }
}

/// Пул непересекающихся регионов (DisjointAllocationPool эталона).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisjointAllocationPool {
    regions: BTreeSet<AddressRegion>,
}

impl DisjointAllocationPool {
    /// Пул из одного региона.
    pub fn new(region: AddressRegion) -> Self {
        Self {
            regions: BTreeSet::from([region]),
        }
    }

    /// Пуст ли пул (IsEmpty эталона).
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    /// Регионы пула.
    pub fn regions(&self) -> &BTreeSet<AddressRegion> {
        &self.regions
    }

    /// Вливает непересекающийся регион (Merge эталона).
    ///
    /// Вход: новый регион без пересечений с пулом. Выход: объединённый
    /// регион. Зависимости: [`AddressRegion::end`].
    /// Побочные эффекты: меняет набор; паникует при нарушении DCHECK.
    pub fn merge(&mut self, new_region: AddressRegion) -> AddressRegion {
        let above = self.regions.range(new_region..).next().copied();
        assert!(
            above.is_none() || above.unwrap().begin >= new_region.end(),
            "Merge: регионы не пересекаются"
        );
        if let Some(above_region) = above {
            if new_region.end() == above_region.begin {
                let mut merged =
                    AddressRegion::new(new_region.begin, new_region.size + above_region.size);
                assert_eq!(merged.end(), above_region.end());
                let below = self.regions.range(..new_region).next_back().copied();
                if let Some(below_region) = below {
                    if below_region.end() == new_region.begin {
                        merged =
                            AddressRegion::new(below_region.begin, below_region.size + merged.size);
                        self.regions.remove(&below_region);
                    }
                }
                self.regions.remove(&above_region);
                self.regions.insert(merged);
                return merged;
            }
        }
        let below = self.regions.range(..new_region).next_back().copied();
        if below.is_none() {
            self.regions.insert(new_region);
            return new_region;
        }
        let below_region = below.unwrap();
        if let Some(above_region) = above {
            assert!(
                below_region.end() < above_region.begin,
                "Merge: ниже и выше не пересекаются"
            );
        }
        if below_region.end() == new_region.begin {
            let merged =
                AddressRegion::new(below_region.begin, below_region.size + new_region.size);
            assert_eq!(merged.end(), new_region.end());
            self.regions.remove(&below_region);
            self.regions.insert(merged);
            return merged;
        }
        assert!(
            below_region.end() < new_region.begin,
            "Merge: ниже не пересекается"
        );
        self.regions.insert(new_region);
        new_region
    }

    /// Выделяет непрерывный регион по всему пространству (Allocate эталона).
    ///
    /// Вход: размер. Выход: регион или пустой при неудаче.
    /// Зависимости: [`Self::allocate_in_region`]. Побочные эффекты: меняет
    /// набор.
    pub fn allocate(&mut self, size: usize) -> AddressRegion {
        self.allocate_in_region(size, AddressRegion::new(0, usize::MAX))
    }

    /// Выделяет регион внутри заданного (AllocateInRegion эталона).
    ///
    /// Вход: размер и ограничивающий регион. Выход: регион или пустой.
    /// Зависимости: [`AddressRegion::overlap`].
    /// Побочные эффекты: дробит или уменьшает найденный регион.
    pub fn allocate_in_region(&mut self, size: usize, region: AddressRegion) -> AddressRegion {
        let candidates: Vec<AddressRegion> = self.regions.iter().copied().collect();
        let position = candidates.partition_point(|candidate| candidate.begin < region.begin);
        let start = position.saturating_sub(1);
        for old in candidates.into_iter().skip(start) {
            let overlap = old.overlap(region);
            if size > overlap.size {
                continue;
            }
            let allocated = AddressRegion::new(overlap.begin, size);
            self.regions.remove(&old);
            if size == old.size {
                // Использован весь регион.
            } else if allocated.begin == old.begin {
                self.regions
                    .insert(AddressRegion::new(old.begin + size, old.size - size));
            } else if allocated.end() == old.end() {
                self.regions
                    .insert(AddressRegion::new(old.begin, old.size - size));
            } else {
                self.regions
                    .insert(AddressRegion::new(old.begin, allocated.begin - old.begin));
                self.regions.insert(AddressRegion::new(
                    allocated.end(),
                    old.end() - allocated.end(),
                ));
            }
            return allocated;
        }
        AddressRegion::default()
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_disjoint_allocation_pool::*;

    /// Регион [begin, begin+size).
    fn region(begin: usize, size: usize) -> AddressRegion {
        AddressRegion::new(begin, size)
    }

    /// Пересечение и конец региона.
    #[test]
    fn region_helpers() {
        assert_eq!(region(10, 5).end(), 15);
        assert_eq!(region(10, 5).overlap(region(12, 10)), region(12, 3));
        assert_eq!(region(10, 5).overlap(region(20, 1)), region(20, 0));
        assert!(region(10, 0).is_empty());
        assert!(!region(10, 0).contains_address(10));
        assert!(!region(10, 0).contains_range(10, 0));
        assert!(!region(10, 0).contains_region(region(10, 0)));
        let outer = region(10, 5);
        assert!(outer.contains_address(10));
        assert!(outer.contains_address(14));
        assert!(!outer.contains_address(9));
        assert!(!outer.contains_address(15));
        assert!(outer.contains_range(12, 3));
        assert!(!outer.contains_range(12, 4));
        assert!(outer.contains_region(region(12, 2)));
        assert!(!outer.contains_region(region(9, 1)));
    }

    /// Выделение с начала, из остатка и отказ.
    #[test]
    fn allocate_sequential() {
        let mut pool = DisjointAllocationPool::new(region(100, 100));
        assert_eq!(pool.allocate(50), region(100, 50));
        assert_eq!(
            pool.regions().iter().copied().collect::<Vec<_>>(),
            vec![region(150, 50)]
        );
        assert_eq!(pool.allocate(60), AddressRegion::default());
        assert_eq!(pool.allocate(50), region(150, 50));
        assert!(pool.is_empty());
        assert_eq!(pool.allocate(1), AddressRegion::default());
    }

    /// Выделение в ограниченном регионе дробит найденный регион.
    #[test]
    fn allocate_in_region() {
        let mut pool = DisjointAllocationPool::new(region(100, 100));
        assert_eq!(
            pool.allocate_in_region(20, region(120, 50)),
            region(120, 20)
        );
        assert_eq!(
            pool.regions().iter().copied().collect::<Vec<_>>(),
            vec![region(100, 20), region(140, 60)]
        );
        assert_eq!(
            pool.allocate_in_region(70, region(120, 50)),
            AddressRegion::default()
        );
        // Выделение в конце региона усекает его с конца.
        let mut end_pool = DisjointAllocationPool::new(region(100, 100));
        assert_eq!(
            end_pool.allocate_in_region(20, region(180, 50)),
            region(180, 20)
        );
        assert_eq!(
            end_pool.regions().iter().copied().collect::<Vec<_>>(),
            vec![region(100, 80)]
        );
    }

    /// Слияние с соседом сверху, снизу, с обоими и без соседей.
    #[test]
    fn merge_cases() {
        let mut above = DisjointAllocationPool::new(region(120, 10));
        assert_eq!(above.merge(region(110, 10)), region(110, 20));
        assert_eq!(above.regions().len(), 1);

        let mut below = DisjointAllocationPool::new(region(100, 10));
        assert_eq!(below.merge(region(110, 10)), region(100, 20));
        assert_eq!(below.regions().len(), 1);

        let mut both = DisjointAllocationPool::new(region(100, 10));
        both.merge(region(120, 10));
        assert_eq!(both.merge(region(110, 10)), region(100, 30));
        assert_eq!(both.regions().len(), 1);

        let mut separate = DisjointAllocationPool::new(region(100, 10));
        separate.merge(region(130, 10));
        assert_eq!(separate.merge(region(115, 5)), region(115, 5));
        assert_eq!(separate.regions().len(), 3);
    }
}
