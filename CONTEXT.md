# Focus

Focus defines when configured internet domains should be unavailable and the intentional exceptions a user can make to scheduled blocking.

## Language

**Domain**:
A normalized hostname configured as a blocking target.
_Avoid_: Site, URL, page

**Profile**:
A named collection of Domains and Schedules used for one focus purpose.
_Avoid_: Group, task

**Schedule**:
A recurring weekly interval associated with a Profile.
_Avoid_: Timer, session

**Scheduled Block**:
The unavailability of a Domain caused by at least one enabled Profile with an active Schedule.
_Avoid_: Manual block, session

**Break**:
A temporary global exception that suspends a Scheduled Block for selected Domains.
_Avoid_: Unlock, profile pause

**Manual Session**:
A user-initiated blocking interval for one Profile that is independent from Breaks.
_Avoid_: Schedule, Break

## Relationships

- A **Profile** contains zero or more **Domains** and zero or more **Schedules**
- A **Domain** can belong to one or more **Profiles**
- An active **Schedule** produces **Scheduled Blocks** for its Profile's Domains
- A **Break** suspends every **Scheduled Block** for each selected Domain until it expires or the Domain leaves all active Schedules
- A **Manual Session** is not affected by a **Break**

## Example dialogue

> **Dev:** "If `youtube.com` belongs to both work and study, does its Break disable either Profile?"
> **Domain expert:** "No. The Break temporarily suspends the Scheduled Block for that Domain; both Profiles and their Schedules remain unchanged."

## Flagged ambiguities

- "site" was used for both a hostname and a broader website — resolved: Focus selects a configured **Domain**.
- "blocked now" could include manual and scheduled blocking — resolved: **Break** applies only to **Scheduled Blocks**.
