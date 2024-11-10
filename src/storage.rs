/*
This module will manage the recipes and other data storeed on the permanent flash.
*/

//TODO: NVS_OFFSET everywhere is messy. A PartitionStorage should handle that.

use core::ffi::CStr;

use alloc::{string::{String, ToString}, vec::Vec};
use embedded_storage::{ReadStorage, Storage};
use esp_println::println;
use esp_storage::{FlashStorage, FlashStorageError};

const MAGIC: [u8; 8] = [b'C', b'O', b'O', b'K', b'I', b'D', b'O', b'O'];
const NVS_OFFSET: u32 = 0x10000;
const VERSION: u32 = 0x00000001;

const HEADER_LEN:        usize = 16;
const RECIPE_HEADER_LEN: usize = 40;

#[derive(Default)]
struct Header {
    // Used to identify if the storage contains a valid cookidoo configuration.
    // Value must be COOKIDOO
    magic: [u8; 8],

    // Config version
    version: u32,

    // Address to the first recipe in the partiton
    first_recipe_offset: u32,
}

impl Header {
    pub fn new() -> Header {
        let mut header= Header {
            .. Default::default()
        };

        header.magic = MAGIC;
        header.version = VERSION;

        header
    }

    pub fn from_flash(flash: &mut FlashStorage, offset: u32) -> Result<Header, FlashStorageError> {
        let mut header: Header = {
            Default::default()
        };
        let mut data: [u8; HEADER_LEN] = [0; HEADER_LEN];

        match flash.read(offset, &mut data) {
            Ok(_) => {}
            Err(e) => {
                println!("{e:?}");
                return Err(e);
            }
        }

        header.magic.clone_from_slice(&data[..8]);
        header.version = u32::from_ne_bytes(data[8..12].try_into().unwrap()); 
        header.first_recipe_offset = u32::from_ne_bytes(data[12..16].try_into().unwrap()); 

        Ok(header)
    }

    pub fn to_flash(&self, flash: &mut FlashStorage, offset: u32) -> Result<(), FlashStorageError> {
        let mut data: [u8; HEADER_LEN] = [0; HEADER_LEN];

        data[..8].copy_from_slice(&self.magic);
        data[8..12].copy_from_slice(&self.version.to_ne_bytes());
        data[12..16].copy_from_slice(&self.first_recipe_offset.to_ne_bytes());

        flash.write(offset, &data)?;

        Ok(())
    }
}

// Each recipe has a header, that contains just it's size for now.
#[derive(Default)]
struct RecipeHeader {
    // Stored data
    // Next recipe offset. If 0, this is the last recipe in the list
    next_recipe: u32,

    // Unique name, this will identify the recipes
    name: [u8; 32],

    // Size of the instructions that follow this header
    size: u32,

    // Extra info
    // Address of this header in the partition
    // FIXME: Might be moved to Recipe
    address: u32,
}

impl RecipeHeader {
    pub fn new() -> RecipeHeader {
        RecipeHeader {
            .. Default::default()
        }
    }

    pub fn from_flash(flash: &mut FlashStorage, offset: u32) -> Result<RecipeHeader, FlashStorageError> {
        let mut header = Self::new();
        let mut data = [0u8; RECIPE_HEADER_LEN];

        match flash.read(offset, &mut data) {
            Ok(_) => {}
            Err(e) => {
                println!("{e:?}");
                return Err(e);
            }
        }

        header.next_recipe = u32::from_ne_bytes(data[..4].try_into().unwrap());
        header.name.clone_from_slice(&data[4..36]);
        header.size = u32::from_ne_bytes(data[36..40].try_into().unwrap());

        Ok(header)
    }

    pub fn to_flash(&self, flash: &mut FlashStorage, offset: u32) -> Result<(), FlashStorageError> {
        let mut data = [0u8; RECIPE_HEADER_LEN];

        data[..4].copy_from_slice(&self.next_recipe.to_ne_bytes());
        data[4..36].copy_from_slice(&self.name);
        data[36..40].copy_from_slice(&self.size.to_ne_bytes());

        flash.write(offset, &data)?;

        Ok(())
    }
}

pub struct Recipe {
    header: RecipeHeader
}

impl Recipe {
    pub fn name(&self) -> String {
        CStr::from_bytes_until_nul(&self.header.name).unwrap().to_str().unwrap().to_string()
    }
}

pub struct Config {
    flash: FlashStorage,
}

impl Config {
    pub fn init() -> Result<Config, FlashStorageError> {
        let mut flash = FlashStorage::new();
        let header = Header::from_flash(&mut flash, NVS_OFFSET)?;

        if header.magic != MAGIC || header.version != VERSION {
            println!("Invalid Config magic ({:02x?}) or version ({})", header.magic, header.version);
            let header = Header::new();
            header.to_flash(&mut flash, NVS_OFFSET)?;
        }

        Ok(Config { flash })
    }

    pub fn reset() -> Result<Config, FlashStorageError> {
        let mut flash = FlashStorage::new();

        let header = Header::new();
        header.to_flash(&mut flash, NVS_OFFSET)?;

        Ok(Config { flash })
    }

    // TODO: Should be private, use an iterator. Config should also becore RecipeBook
    pub fn recipes(&mut self) -> Result<Vec<Recipe>, FlashStorageError> {
        let mut recipes = Vec::new();
        let header = Header::from_flash(&mut self.flash, NVS_OFFSET)?;

        if header.first_recipe_offset == 0 {
            return Ok(recipes);
        }

        let mut recipe_header = RecipeHeader::from_flash(&mut self.flash, NVS_OFFSET + header.first_recipe_offset)?;
        recipe_header.address = header.first_recipe_offset;

        let mut next_addr = recipe_header.next_recipe;

        recipes.push(Recipe {header: recipe_header});

        loop {
            if next_addr == 0 {
                return Ok(recipes);
            }
             
            recipe_header = RecipeHeader::from_flash(&mut self.flash, NVS_OFFSET + next_addr)?;
            recipe_header.address = next_addr;

            next_addr = recipe_header.next_recipe;

            recipes.push(Recipe {header: recipe_header});
        }
    }

    // TODO: Would be interesting to have an iterator on recipes later
    pub fn recipe_count(&mut self) -> Result<usize, FlashStorageError> {
        Ok(self.recipes()?.len())
    }

    fn add_first_recipe(&mut self, name: [u8; 32]) -> Result<(), FlashStorageError> {
        let mut header = Header::from_flash(&mut self.flash, NVS_OFFSET)?;
        header.first_recipe_offset = HEADER_LEN as u32; // Make sure this is aligned on 4 bytes

        let mut recipe_header = RecipeHeader::new();
        recipe_header.name.clone_from_slice(&name);
        recipe_header.size = 40;

        recipe_header.to_flash(&mut self.flash, NVS_OFFSET + header.first_recipe_offset)?;
        header.to_flash(&mut self.flash, NVS_OFFSET)
    }

    pub fn add_recipe(&mut self, name: &str) -> Result<(), FlashStorageError> {
        if name.len() >= 32 {
            return Err(FlashStorageError::Other(-2));
        }

        let mut name_slice = [0u8; 32];
        name_slice[..name.len()].clone_from_slice(&name.as_bytes());

        let mut recipes = self.recipes()?;
        let last_recipe = match recipes.last_mut() {
            None => return self.add_first_recipe(name_slice),
            Some(rh) => rh,
        };

        let new_recipe_offset = last_recipe.header.address + RECIPE_HEADER_LEN as u32 + last_recipe.header.size;
        let mut new_recipe = RecipeHeader::new();
        new_recipe.name.clone_from_slice(&name_slice);
        new_recipe.size = 40;

        new_recipe.to_flash(&mut self.flash, NVS_OFFSET + new_recipe_offset)?;

        last_recipe.header.next_recipe = new_recipe_offset;
        last_recipe.header.to_flash(&mut self.flash, NVS_OFFSET + last_recipe.header.address)

    }

    pub fn remove_recipe(&mut self, recipe: &Recipe) -> Result<(), FlashStorageError> {
        let mut to_remove_idx = 0;
        let mut recipes = self.recipes()?;

        for r in &recipes {
            if r.name() == recipe.name() {
                break;
            }
            to_remove_idx += 1;
        }

        if to_remove_idx == 0 {
            let mut header = Header::from_flash(&mut self.flash, NVS_OFFSET)?;
            header.first_recipe_offset = recipes.get(1).or(Some(&Recipe {header: RecipeHeader::new()})).unwrap().header.address;
            header.to_flash(&mut self.flash, NVS_OFFSET)
        } else if to_remove_idx == recipes.len() {
            Err(FlashStorageError::Other(-3))
        } else {
            recipes[to_remove_idx - 1].header.next_recipe = recipes[to_remove_idx].header.next_recipe;
            recipes[to_remove_idx - 1].header.to_flash(&mut self.flash, NVS_OFFSET + recipes[to_remove_idx - 1].header.address)
        }
    }
}
/*
mod tests {

    fn 
}*/