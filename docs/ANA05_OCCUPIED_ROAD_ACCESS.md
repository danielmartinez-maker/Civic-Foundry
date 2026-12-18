# ANA-05: Occupied parcel road access

Open **City**, then **Check road access**. This snapshot lists occupied cadastral parcels with live frontage on the same physical road component as a registered regional gateway, frontage on other components, or no live recorded frontage. With no registered gateway on the road network, parcels with frontage are counted separately; the audit does not call them isolated. Multiple occupied buildings on one parcel count once, and one qualifying frontage is sufficient.

The first twelve alerts in stable parcel-ID order can center the map on the parcel. The snapshot resets on load and never runs in the simulation tick. This is physical road continuity only, not legal access, turn permission, footpath accessibility, usable capacity or journey time. It uses the existing cadastral, road-component and regional gateway owners; no save state changes.
