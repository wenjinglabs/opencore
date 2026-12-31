// Only inside the isolated source-included actual Inventory module.
// Reuses its checked bound item/pack, slot plan, pull, put and commit.
impl Inventory{
    pub(crate) fn apply_registry_recipe(&mut self,pack:&Pack,bag:&crate::Key,output_raw:u16,output_count:u8)->R<CraftResult>{
        self.pack(pack)?;
        let output=self.bind_raw(pack,output_raw)?;
        let(raw_out,limit)=self.item(pack,output)?;
        if output_count==0||output_count>limit||!bag.is_bag()||bag.len()==0||bag.len()>manifest::MAX_INGREDIENTS{return Err(Error::InvalidRecipe)}
        let mut consumed=0u16;let mut previous=0u16;
        for(raw,n)in bag.entries(){
            let item=self.bind_raw(pack,raw)?;let(id,max_stack)=self.item(pack,item)?;
            // Shaped counts may aggregate across multiple exact cells.
            // Each cell was checked individually; defensively bound total.
            if id<=previous||id==raw_out||n==0||n>u16::from(max_stack)*crate::MAX_TOKENS as u16{return Err(Error::InvalidRecipe)}
            consumed=consumed.checked_add(n).ok_or(Error::InvalidRecipe)?;
            previous=id;
        }
        if consumed==0||consumed>crate::MAX_CONSUMED{return Err(Error::InvalidRecipe)}
        let mut plan=self.slots;
        let active=&mut plan[..self.len()];
        for(raw,n)in bag.entries(){if !pull(active,raw,n){return Err(Error::Insufficient)}}
        if !put(active,raw_out,limit,u16::from(output_count)){return Err(Error::NoRoom)}
        self.commit(plan);
        Ok(CraftResult{output,count:output_count,consumed})
    }
}
