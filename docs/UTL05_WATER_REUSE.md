# Reusing treated wastewater

Open **Budget → Sewage charges → Treated wastewater**. The default is **Discharge all**. Choose **Reclaim for plant tanks** to put advanced treatment in service citywide from the next water pass. This is an operating choice, separate from the prices set by the mayor or utility board. The current slice does not model installation cost, energy or water chemistry.

Every ten ticks the existing water network first delivers from existing stocks and production. Each connected plant then treats its queue and incoming sewage. A plant with reuse enabled can return `min(floor(treated / 2), free tank capacity)` units to its own 150-unit tank. The rest of the treated effluent is discharged; the pending queue and untreated spills remain separate. A plant that treated 61 units with 12 units of tank space returns 12 and discharges 49. A broken or disconnected plant cannot treat or recover water. A full tank takes none.

The stored water can be used on later passes, including during an outage. It does not count as a new intake, as twice-delivered water, or as a second bill. Turning reuse off leaves already stored water in place. Budget shows measured totals and the tick; a plant’s Inspector shows its own volumes. After loading, fresh measurements appear only when water next flows. The option is omitted from saves when off and uses the current save format.
