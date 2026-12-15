//! Перенос слоя представления значений эталона (`v8/src/objects`):
//! тегированные указатели, Smi и TaggedIndex без сжатия указателей
//! (64-битная целевая схема эталона).

pub mod elements_kind;
pub mod accessor_info;
pub mod accessor_pair;
pub mod byte_array;
pub mod cell;
pub mod cons_string;
pub mod descriptor_array;
pub mod descriptor_array_header;
pub mod descriptor_array_sort;
pub mod fixed_array;
pub mod fixed_array_base;
pub mod fixed_double_array;
pub mod primitive_array_base;
pub mod property_cell;
pub mod property_details;
pub mod roots;
pub mod representation;
pub mod hash_seed;
pub mod heap_number;
pub mod heap_object;
pub mod instance_type;
pub mod map;
pub mod map_bits;
pub mod map_fields;
pub mod map_word;
pub mod name;
pub mod oddball;
pub mod seq_one_byte_string;
pub mod seq_two_byte_string;
pub mod sliced_string;
pub mod slots;
pub mod string;
pub mod string_hasher;
pub mod thin_string;
pub mod slots_heap;
pub mod slots_mem;
pub mod smi;
pub mod tagged;
pub mod tagged_field;
pub mod tagged_index;
pub mod tagged_member;
pub mod unaligned_slot;
pub mod unaligned_member;
