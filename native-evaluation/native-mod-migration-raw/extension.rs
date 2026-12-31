// (included after pinned migration source)
// Explicit cold, checked MCS2 codec construction experiment.
const RAW_HEADER:usize=52;
const RAW_END:usize=registry::SECTION_BYTES-4;
const _:()=assert!(RAW_HEADER+2*registry::CELLS==RAW_END);

impl MigrationPlan<'_>{
    /// Equivalent storage-only conversion through the existing checked codec.
    /// No raw StateId construction, unsafe code, alternate permissive decoder,
    /// file IO or mutation. Source and target Pack/registry scopes and the
    /// immutable validated mapping are exactly those of migrate_section.
    pub fn migrate_section_raw(&self,old_pack:[u8;32],input:&[u8])->R<SectionMigration>{
        if old_pack!=self.identity.old_pack{return Err(Error::Identity)}
        let source=Section::load(input,self.old.registry())?;
        // Header and origin copied ONLY after actual full source validation.
        // Retain original format, replace fingerprint and every state code.
        let mut wire=Vec::new();
        wire.try_reserve_exact(registry::SECTION_BYTES).map_err(|_|Error::Allocation)?;
        if wire.capacity()!=registry::SECTION_BYTES{return Err(Error::Allocation)}
        wire.extend_from_slice(&input[..RAW_HEADER]);
        wire[8..40].copy_from_slice(&self.identity.new_registry);
        let mut rewritten=0;
        for (i,&s) in source.cells().iter().enumerate(){
            let raw=s.raw();
            let target=self.required(Kind::State,raw,i)?;
            let id=self.new.registry().from_raw(target).ok_or(Error::Conflict)?;
            let line=self.new.registry().canonical(id).ok_or(Error::Conflict)?;
            if self.old.registry().canonical(s)!=Some(line){return Err(Error::Conflict)}
            rewritten+=usize::from(target!=raw);
            wire.extend_from_slice(&target.to_le_bytes());
        }
        assert_eq!(wire.len(),RAW_END);
        let crc=registry::crc32(&wire);wire.extend_from_slice(&crc.to_le_bytes());
        // Actual checked constructor verifies exact format/version/fp/origin,
        // checksum and all raw codes; compare every code against mapping.
        let target=Section::load(&wire,self.new.registry())?;
        if target.origin()!=source.origin()||target.fingerprint()!=self.identity.new_registry{return Err(Error::Conflict)}
        for(i,(&s,&t))in source.cells().iter().zip(target.cells()).enumerate(){
            if self.required(Kind::State,s.raw(),i)?!=t.raw(){return Err(Error::Conflict)}
        }
        // Existing canonical emitter remains authoritative. Reject any
        // divergence from its exact bytes, including future format drift
        // (generator additionally pins all original source dependencies).
        let bytes=target.save(self.new.registry())?;
        if wire!=bytes{return Err(Error::NonCanonical)}
        // Candidate wire has served its purpose; do not retain both buffers.
        drop(wire);
        Ok(SectionMigration{identity:self.identity,origin:source.origin(),cells:source.cells().len(),rewritten,source_sha256:digest(input),target_sha256:digest(&bytes),bytes})
    }
}
