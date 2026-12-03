# Changelog

## 0.14.0

Needs HR 0.26 (package `hr` 0.14) for the caller in HR. The connector package `itsm_hr` 0.1.0 (the connector app
`itsm-hr`) is new: one read-only action, `caller_in_hr`, on Incident and on CatalogRequest; no field.

- **The caller as HR knows them** (where HR is installed). `caller_in_hr` asks HR's `hr.company.find_employee` and
  `hr.company.people` with the viewer's own rights and answers name, department, designation and manager, or
  `{"known": false}` when HR does not know the caller or does not answer this person. Nothing of HR is stored on the
  record. The request page and the major incident's page show it under the caller (a card, only when known).

## 0.13.2

The `itsm` package is 0.8.2: four fields on IT Services Settings (`chat_connection`, `chat_channel`, `open_base`,
`major_chat_made`) and a rule.

- **A major incident is posted to chat.** Two automations, made once by the upkeep (`src/major_chat.json`), call Comms'
  chat connection named in the settings (`chat_slack`'s `post` with the channel, or `chat_teams`' `post` with a button to
  open the incident) when an incident becomes major: its number, priority and title and a link to it. The workspace's
  https address is required once a chat connection is named. Nothing is posted while none is.

## 0.13.1

The `itsm` package is 0.8.1: one hidden field on Incident (`alert_key`, unique) and one connection description.

- **Monitoring alerts open incidents.** The connection `itsm_monitoring_alerts` (offered turned off) takes a monitor's
  webhook (Alertmanager's shape) with a token: each alert opens one incident as the system, marked as fetched from outside,
  titled by the alert's name with its summary, High impact and urgency. The same alert never opens a second incident; an
  alert without a name opens nothing; a resolved alert changes nothing.

## 0.13.0

Needs a platform whose messages take a notification kind (`notice`). The `itsm` package is 0.8.0: one field on Incident
(`paged_at`), one action (`page`), one message template (`itsm.page`); `app.yaml` declares the notification kind `page`.

- **Page the Group** (`Incident.page`). Every member of the incident's assignment group is sent `itsm.page` in the app,
  as the notification kind `itsm.page` (a push by default), and by text where a text channel is on and the group's
  on-call roster gives them a number. The Service Desk or a Change Manager presses it; a second page within a minute is
  refused; a group with no members is refused.
- **A major incident pages its group once**, as the system, when it becomes major and has a group.
- **Mail and text intake** is a Comms inbound route to `itsm.incident.create` (README); IT Services adds no code for it.

## 0.12.0

Needs Forms 0.9 (package `forms` 0.2) for the survey. The connector package `itsm_forms` 0.1.0 (the connector app
`itsm-forms`) is new: one field on IT Services Settings and three on Incident.

- **Satisfaction surveys** (where Forms is installed). IT Services Settings name a published survey with a CSAT metric;
  when an incident is resolved its caller is invited by Forms' operation `forms.form.send_survey`, once per resolution
  (`csat:{incident}:{n}`), so an incident reopened and resolved again is asked again. The score Forms reports
  (`forms.survey_answered`) is kept on the incident, the latest revision of the answer only. A survey Forms refuses never
  stops the resolution; it is logged.

## 0.11.0

Needs a platform with Studio's `studio:` package section (S8) and, for the panel, Ferrum-Frontend's `DashboardPanel`. The
`itsm` package is 0.7.2: a `studio:` section, no entity changes. `ui/dist` is to be rebuilt.

- **The service dashboard.** With Studio installed, the package ships the dashboard **ITSM service**: three cards (open
  incidents, resolution targets missed in the last 30 days, major incidents open) and four charts (open incidents by
  priority, incidents opened by week, changes by state, open requests by category), with a filter by assignment group
  that narrows each widget whose entity has that field. Shared with the Service Desk and Change Managers; every figure is
  read with the viewer's own rights, and someone it is not shared with is not told it exists.
- **On the desk.** "Service at a glance" shows the dashboard at the foot of the desk, only to a person who may open it.

## 0.10.1

Needs a platform with agent classes (AG-4). The `itsm` package is 0.7.1 and `itsm_telecom` 0.1.1: no field, entity or
action changes.

- **What an agent's call of each operation is.** Every entity says what its record operations move, decide and send
  (`agent:`): the priority matrix, change types, change templates, freezes and discovery sources decide what later records
  may do, as do four settings (who approves a change, a change in a freeze, closing a problem, days to reopen); creating or
  changing an incident or a catalog request sends mail to its caller. Every action without effects says it moves no money;
  approving or rejecting a request or a change is a person's decision, and cancelling a request is destructive. An agent's
  call of one of them waits for a person or runs as the workspace sets for that class.

## 0.10.0

Needs the same platform as 0.6.0 and, for paging, Telecom 0.9. The `itsm` package is 0.7.0: one new action on Incident,
`acknowledge`. The connector package `itsm_telecom` 0.1.0 (the connector app `itsm-telecom`) is new: it adds the entity
`OnCallPerson` and four fields and one action on Incident. `ui/dist` rebuilt (the name catalogs).

- **Take It** (`Incident.acknowledge`). The incident is In Progress and, when it had no assignee, the person who took it is
  the assignee. The Service Desk or a Change Manager presses it; a repeat under the key answers what was done.
- **Page the on-call engineer by a call** (where Telecom is installed). An assignment group has a roster
  (`OnCallPerson`: person, number, position). **Call the On-Call Engineer** (`Incident.page_on_call`) calls the next person
  through Telecom's operation `telecom.telecom_call.create` (one call per incident and position, under a key), which reads the
  incident out and asks for 1 to take it or 2 to pass it on. A press of 1 takes the incident through Take It, once; a 2,
  nothing pressed, busy, no answer, a failed or cancelled call calls the next person; with no one left the incident says
  Nobody Left. A call Telecom's simulator played counts only in a sandbox: a simulated press elsewhere takes nothing and calls
  no one. Only the call the incident waits on is heard, once.
- **What changes for a test or a server:** `register` takes IT Services' own handle, so it is called inside the platform's
  registration, `hooks.app("itsm", …)`, as the server does.
- Not built: schedules by day and week, escalation by time, and voice codes.

## 0.9.0

Needs the same platform as 0.6.0. The `itsm` package is 0.6.0: one new entity, `Release`, and one field on ItChange
(`release`). `ui/dist` rebuilt.

- **Releases group changes.** A release (`REL-2026-00001`) has its deployment plan, rollback plan, notes, owner and window.
  Changes join it with Add a Change and leave with Take a Change Out while it is planned or scheduled; a change is in one
  release at most (a release that was cancelled lets it go), and a closed, rejected or failed change does not join. A
  Change Manager schedules it (it needs its window), marks it deployed only once every change in it is implemented
  (refused with the numbers of those that are not, or when it has none), rolls it back with why, or cancels it. Each change
  keeps its own approval, clash and freeze rules; rolling back a release leaves its changes as they were.
- A change's `release` is set only from the release; the change's page names its release as a link, and the change calendar
  has a Release column.
- Not built: builds and environments, and an approval of the release on top of each change's own.

## 0.8.0

Needs the same platform as 0.6.0. The `itsm` package is 0.5.0: one new entity, `MajorReview` (with its actions table),
one field on Incident (`bridge_url`) and one on IT Services Settings (`update_due_made`). `ui/dist` rebuilt.

- **A major incident's bridge.** Declaring a major incident takes where the people working it meet (the address of a call
  or a channel, `https://` only; anything else refuses the whole declaration, so nothing is sent). The major incident's page
  shows it as a link that opens apart from the page. The subscribers are not sent it: they are the people affected, not the
  people on the call.
- **A reminder when the next update falls due.** A scheduled automation, "IT Services: major incident update due", tells the
  major incident manager at each declared, open major incident's next update time, once for each time; a new time after an
  update schedules the next. It is made once for a workspace by the upkeep; a workspace that edits, switches off or deletes
  it keeps its choice.
- **A post-incident review.** `Incident.open_review` (Start the Review, for the Service Desk or a Change Manager who may
  change the incident) on a resolved declared major incident makes its one review (`PIR-2026-00001`) with the resolution as
  its summary and the manager as its owner, or finds the one it has. A review keeps what happened and when, the root cause,
  what went well, what to improve and actions with an owner and a day; published, it says its root cause.
- Not built: opening a call or a chat channel automatically, stakeholder groups beyond the service's subscribers, a public
  status page.

## 0.7.0

Needs the same platform as 0.6.0. The `itsm` package is 0.4.0: one new entity, `DiscoverySource` (its table is made by the
package update). Its labels are in the Arabic and Hindi name catalogs.

- **Discovery goes through a declared operation** (a fault: `POST /api/app/itsm/discovery` created and updated items with
  engine rights outside any operation, one transaction per lookup and per write, and no agent could do it). Each item is
  reported by `itsm.discovery_source.report_item` on the source's record: one item, one transaction with the source's row
  locked, one receipt kept seven days. The route keeps its body and its answer (`{created, updated, refused}`) and only calls
  that operation, once per item, under the request's `Idempotency-Key` (or one it makes) plus the item's place, so a report
  sent again does nothing twice. An agent calls the same operation; `details` is the text of a JSON object.
- **Sources are records.** A Configuration Manager registers each tool's source under Discovery Sources and may switch it
  off; reports from a name with no record, or from a source switched off, are refused. A tool's account (Discovery Agent)
  reads sources and presses the operation, which checks its role and never writes the source; it cannot change a source's
  priority. **What a tool must
  do first changes:** its source must be registered. A workspace whose tools reported before gets a source for each name its
  items carry, by the upkeep, once.
- **The stronger source keeps an item**: where two report one item, the one with the lower priority number keeps it; a
  weaker one is refused as before ("reported by …, another source"). A source with no record counts as the weakest.
- **More relations**: `depends_on` and `connects_to` are reported as `runs_on` is, each added once; one naming an item later
  in the same report is linked on a second pass; one that would loop is refused with why and the item is still taken in.
- **Retire when not seen**: each source says after how many days an item it no longer reports is not seen (7 by default)
  and whether such an item is only flagged (as before) or retired as well.

## 0.6.3

Needs the same platform as 0.6.0. The `itsm` package is 0.3.0 (declarations only: no table changes, no record changes).

- **A caller's and a subscriber's data is declared** (a fault: the package declared none, so an erasure blanked nothing in
  IT Services and its answer named the package as declaring nothing). `personal_data` now covers a caller on incidents and
  catalog requests (address, name and phone, found by address or phone, listed by name for a person to judge), the copy of
  the caller's address on notes, and a subscriber's row on a configuration item (only their row goes). Staff addresses
  (assignees, note authors, group members) are work records, moved by a handover, not erased. Tests
  `a_callers_data_is_found_and_erased`, `an_erasure_leaves_other_callers_alone` (`tests/contracts_it.rs`).
- **Every action says what it promises.** Each of the 21 actions carries a `contract`: its effect (the three major-incident
  messages are outside effects whose delivery a person settles; the rest are transactional), what it returns and what
  "done" means, from its handler. An agent calls them as `itsm.<entity>.<action>` through the gate, under a key; a repeat
  under the key answers what was done. Tests `every_action_says_what_done_means`,
  `major_incident_messages_are_outside_effects`, `complete_task_repeats_under_one_key`, `a_change_without_a_key_is_refused`,
  `someone_without_the_right_is_refused`.

## 0.6.2

Needs the same platform as 0.6.0 (its `reports::readable_choice`, `readable_default` and `readable_columns`, on Ferrum's
main since K0-1). No database or interface change.

- **Reports group, filter and show only what the caller may read** (S9 K0-7). A grouping by a field the caller cannot read
  (Priority, Assignment Group and its name, Category and its name, Assignee, Month or Age) is refused; with none chosen, a
  report falls back from Priority to the next grouping the caller reads; a column of a field they cannot read (a resolution
  or response target's state, the hours worked out from when an incident was opened, a request's or a change's status) is
  left out of the columns, the rows and the totals; a report whose rows are made of such a field (the open incidents'
  status, the period's date, Change Success's class, the calendar's window) is refused rather than answered. The change
  calendar names the freeze a change falls in only to whoever reads freezes. Open Incidents also offers Month, which it
  already took. Tests in `tests/reports_it.rs`: `a_report_refuses_grouping_by_a_field_the_caller_cannot_read`,
  `a_report_s_default_falls_back_to_a_readable_grouping`, `a_report_leaves_out_columns_the_caller_cannot_read`.

## 0.6.1

Needs the same platform as 0.6.0. No database or interface change.

- **Confirming or rejecting a resolution needs the right to change the incident** (S9 K0-6). Both actions were declared
  `permission: read`, so anyone who could read an incident (a Change Manager, a Configuration Manager) could close it, or
  reopen it with a comment in the caller's name. They are `permission: write` now: the caller presses them through IT Self
  Service's rule, which names them, on the incidents that are theirs; the desk, who may change incidents, presses them for a
  caller (one who confirmed by phone); anyone else is refused and nothing changes. Test
  `a_change_manager_cannot_close_an_incident_for_its_caller` (`tests/desk_it.rs`).

## 0.6.0

Needs Ferrum 0.4.0 (apps' upkeep runs one workspace at a time, on whichever replica is free). No database or interface change.

**Upkeep is one workspace's.** `maintenance(k, tenant)` and `maintenance_at(k, tenant, now)` do ITSM's upkeep (working calendar, defaults, items not reported, and with the connector the assets shown on items) for the one workspace the platform hands them; the list of workspaces and the installation check are the platform's. The connector check stays.

## 0.5.1

Needs the same platform as 0.5.0. No database change. Interface only, `ui/dist` rebuilt with Ferrum-Frontend `06bd1a2`.

- The two routes to the screens apps no longer have (`apps/:app/settings`, `x/:app/:page`) are gone.
- The page starts through the frontend's `mountApp`, which keeps lists fresh for 30 seconds (IT Services said 5); the
  interface lint has no baseline file any more.

## 0.5.0

Needs the same platform as 0.4.2. No interface change. The `itsm` package has no SQL of its own any more: its two
files only converted records of earlier releases, and no installation was ever made from them, so a database is made
afresh.

- **`001_targets.sql`** put incidents and requests that were open when targets moved onto the platform's clock onto
  it, from the dropped `breached` column and the old hour counts. Every record ITSM makes starts its targets on that
  clock.
- **`002_request_details.sql`** kept a request's dropped free-text details as an internal note. A request carries the
  answers to its offering's questions.

Tests: desk_it no longer adds the old columns back to run those files.

## 0.4.2

Fixes from the first browser walk (interface only; the server is unchanged).

- **A refused save is seen.** "Save draft" with a field missing looked like a dead button: the messages were far down the page. On a refused save (the form's own check or the server's refusal) the cursor now goes to the first field in error and the page scrolls to it, a summary at the top lists every field as a link to it, and the step that holds one is marked "Needs attention". The same in the catalog request, the problem form and the dialogs of the major incident (declare, update, resolve). Pressing again with the same refusal takes the focus again.
- **A board with too few members.** The route panel said "2 of 0 members of Change Board approve". The seeded groups have no members, and the server refuses `submit_change` ("its approving group has N members and the type asks M of them to approve: add members to the group"; the same for a high-risk group with none). The panel now says the group has no members (or how many it has against how many are asked), who adds them (a link to the group's record, `/e/ItGroup/{id}`, where Configuration Manager and administrators may write), and "Save and submit" is not offered until then; the draft can still be saved.
- **A test over the real route table** (`ui/src/routes.test.tsx`, the table now in `routes.tsx`): a new and an existing record of each entity, through the app's own screens and through the records frame's generic form, must reach their page with the entity from the address and leave the loading state. (CRM's forms hung on "Loading…" because its routes carried no entity; ITSM's routes are `e/:entity/:id`, so it never had that fault.)

## 0.4.1

The interface's own screens for what 0.3 and 0.4 added (generic record forms still show every field). Rebuilt with Ferrum-Frontend as it is on its main.

- **The desk** (`/`): your queue and your team's (incidents, requests and their tasks; a team is the assignment groups you are a member of), what waits for your decision (the platform's approvals asked of you, and, for a Change Manager, what one Change Manager decides), the targets breached or at risk across incidents, requests and tasks, a banner for each major incident with its next update, and a quick report whose title is matched to known errors as it is typed (`GET /suggest`). A person with no desk (the portal's IT Self Service, a Requester) sees only their own, and a part they may not read is left out.
- **Change** (`/change/new`, `/change/{id}`): the change as a flow (type, item and what it also affects, the risk questionnaire, plans, window). The risk, impact, route and who approves are asked of the server as the form is filled (`POST /ItChange/_calc`), so the score and the route shown are the ones saving keeps; collisions and a freeze are said in the server's words, and a freeze that will refuse the save is said before it. Submitted, it shows the platform's approval: who was asked, who answered (a stand-in named), N of M each step needs, reminders and escalations, and Approve and Reject for an approver. Then Done, the review, Close and It failed. A change is raised from an approved template, or the window and title are asked of the template's own action.
- **Change calendar** (`/calendar`): the month as a grid and as a list from `GET /calendar`, a collision and a freeze marked in words, the days of a freeze shaded, filtered by a service or item.
- **Problems** (`/problems`, `/problem/{id}`) and **major incidents** (`/major/{id}`): the list by open, known error and resolved with open incidents counted; a problem's root cause, workaround and what the portal will show, its incidents linked and unlinked, and resolved with it (`resolve_linked_incidents`); a major incident declared, updated and ended with who will be told and the message as it will read.
- **Catalog** (`/catalog`, `/catalog/{id}`, `/request/{id}`): the items as a requester sees them (also a portal person, who reads only the offerings, the published known errors and their own requests), an item's form from its questions (a question asked only when an earlier one has its answer), a request with its approval, who decides, its answers and its fulfilment tasks, each task done by pressing Done. The tasks are left out, and said to be, for one who may not read them.
- **Configuration items** (`/items`, `/ci/{id}`): the items, the classes with their attributes and the relation types with where a failure flows; an item with its attributes, relations and what relates to it, what a failure of it reaches as a tree by ring (to the depth the settings allow, worked out from the relations with the server's rules), and the incidents and changes on it.
- The shell's Create menu opens the change flow and the catalog.
- Not done: the major incident's message is shown as the package ships it, not as a workspace edited it (no route gives a screen a template); the impact tree is worked out in the page from the relations the person may read (a route that gave it would save the requests); the calendar's items filter is by name; new words are in English in the Arabic and Hindi catalogs.

## 0.4.0

The change board the audit found missing, problems and known errors, catalogue approvals and tasks, and classes and relation types for the configuration database. Needs a platform with approval before an action (`on: {action}`, BD-34).

- **Change types and the questionnaire.** `ChangeType` records (seeded Standard, Normal, Emergency; a workspace adds its own), each with a path (Pre-approved, Board, Emergency), the group record whose members approve and how many of them (N of M, 1 to 5), a group for high risk, and whether the change is reviewed afterwards. `RiskQuestion` records, each with choices that score, measure risk or impact; a change answers them and its risk and impact are worked out against two thresholds in the settings. A change keeps its plan, back-out plan, test plan, the items and services it also affects, and a `window_flags` text.
- **Approval is the platform's.** The package ships a policy on the action `approve_change` (`package.yaml`, `approvals`): the group's members, N of them, then, for a high-risk change, one member of the type's high-risk group; reminders after a day and escalation to the Change Managers after two (no calendar, so elapsed time). Which steps apply is the change's `route`, made when the draft is saved: Pre-approved (an approved `ChangeTemplate` on a Pre-approved type: no one decides, and `raise_change` on the template makes the change), Board, Emergency (its own smaller group, reviewed afterwards), or Manager. The members are taken when the change is raised. A Pre-approved type without an approved template goes to the board its type names.
- **What an existing workspace keeps.** The setting `change_approval` is empty until chosen, which reads as Single Manager: route Manager, no step applies, the action runs at once and the rule of 0.3 holds (a Change Manager other than who raised it; a standard change approved on submit). A new workspace starts on Change Board, and on `problem_closes_incidents` Offer, by the upkeep's first round; one upgraded from 0.2 or 0.3 (it has made its notifications, or it has changes) is left empty. Chosen so a release changes nothing for a workspace until an administrator says so, and so that, between the update and the upkeep, a new workspace is on the old rule, never on a board with no members. A workspace that set its own policy on the action keeps it (the platform lets it replace ours). The upkeep also adds, once, the change types, their two groups (with no members: add them before the first change is submitted, which says so otherwise), the risk questions, the class and relation-type seeds, and gives existing changes the type named like their class, items the class named like their type and relations the type named like their kind.
- **Calendar, freezes, collisions.** The report `itsm_change_calendar` and `GET /api/app/itsm/calendar?from_date=&to_date=` list scheduled changes by window with their items and services, the other scheduled changes on one of them in the same window and the freeze they fall in. The setting `freeze_action` (Refuse, the default and what 0.3 did, or Warn) says whether a change in a freeze is refused or flagged; an emergency may always fall in one. Approving over another approved change of the same item is still refused.
- **Review.** `review_change` after implementation: an outcome (Successful, Successful with Issues, Failed), notes, who and when; a failed one may open an incident linked to the change (`Incident.change`). A type that reviews afterwards cannot be closed without it.
- **Problems.** `known_error` and `workaround_visible` on a problem; a visible workaround is kept in step as a `KnownError` record that the service desk finds by search and the portal reads (IT Self Service, published ones only). `GET /api/app/itsm/suggest?q=` gives the five best matches. Closing a problem offers `resolve_linked_incidents` (a configured action) when the setting says Offer; Automatically does as 0.3 did.
- **Major incidents.** `declare_major`, `major_update` and `end_major` on an incident, with a communication plan, a manager and the next update due; each tells the subscribers of the affected service (a table on the configuration item) with the message templates `itsm.major_declared`, `itsm.major_update` and `itsm.major_resolved`, which a workspace edits under Messages.
- **Catalog.** An offering names an approver group and how many of its members approve; one that names none is decided by one Change Manager as before. It also lists fulfilment steps (group, hours, sequence) run in order or at once; a request approved (or made, when it needs none) gets a `RequestTask` per step, each on a target on `itsm_hours` that runs only while it is open, and is fulfilled when the last task is done. The offering's questions and the request's checked answers are what the app already had for a form.
- **Configuration database.** `CiClass` records with declared attributes (kept as the item's `attributes`, checked when it is saved), `RelationType` records that say where a failure flows (To the Item, To the Target, None), seeded with Depends On, Runs On, Part Of and Connects To. The impact route follows them to the depth `impact_depth` (10; 0.3 followed without a bound), never twice; a loop through them is refused. The package describes an outside inventory (`itsm_inventory`, generic, an hourly pull mapped onto items by name), offered turned off. Items come in through the platform's import.
- Not done: the interface's own screens for any of this (generic record forms show the new fields), tasks for a rejected or cancelled request, a pull mapped past name, serial number and location, and interface words for the new names.

## 0.3.0

The service desk closes the gaps an audit against ServiceNow, Jira Service Management, Freshservice, Zendesk and Freshdesk found.

- **Who and what.** An incident and a request have a caller (an address, or a name and contact for someone outside), an assignment group (records: members and a lead) and an assignee who is one of its members, and a category and subcategory (a tree). An incident names the business service. The priority matrix is records (`PriorityMatrix`), seeded with the old values; the app's own matrix is gone. The platform seeds a package's rows only when an administrator installs or updates the app, so the upkeep also adds, once per workspace, any matrix row or category the workspace lacks by its key (never overwriting a row, never bringing back one deleted afterwards): a workspace upgraded from 0.2.x has them within the upkeep's first round, with the calendar and the notifications. Until then, and whenever the matrix has no row for an incident's impact and urgency, the incident is saved as P3 with the four and 24 working hours of the shipped P3 row, and its `matrix_missing` check says so. `assigned_to` is the assignee, label changed, data untouched.
- **Notes.** `ItNote`: work notes (staff only) and comments the caller sees, on an incident, request, problem or change, corrected only by their author within `ItsmSettings.note_edit_minutes` (5), never deleted but by an administrator.
- **Targets.** Response and resolution targets on incidents and requests are the platform's service targets on the working calendar `itsm_hours` (made on first use, every hour of every day in UTC, which is the wall clock the app counted before), paused while Awaiting Caller; the breach is recorded once by the platform. The fixed 4, 8, 24 and 72 hours and `mark_breached` are gone: the hours are the matrix's, an offering's `response_hours` and `fulfil_hours`. The incident's `breached` check is replaced by `resolve_state` and `respond_state`. Incidents and requests open at upgrade keep the clock they had (sql/001_targets.sql): started when opened, running to the moment they were due; one already breached stays breached; no response target is started for them.
- **Self-service.** The portal role IT Self Service: report an incident, ask from the catalog, follow their own with the visible comments, comment, confirm a resolution or reopen it within `ItsmSettings.reopen_days` (5).
- **Catalogue forms.** An offering has questions (kind, required, choices, only-when) and a fulfilment group; a request carries `answers`, checked on the server. The generic `details` text is gone; what existing requests held is kept as an internal note (sql/002_request_details.sql).
- **Notifications.** Seven automations are made once per workspace (`ensure_defaults`), for the caller (received, resolved, done, a comment meant for them) and the assignee; the workspace edits them under Automations.
- **The home.** It marks an open incident whose response or resolution is breached (as the platform recorded it) or at risk (running, with three quarters of the time from opening to its due moment gone), in place of the removed `breached` check; Awaiting Caller counts as open. Arabic and Hindi names for the new words. Rebuilt with Ferrum-Frontend d84d70e.
- **Reports.** Open incidents, target compliance, mean time to resolve, requests by catalogue item, change success.
- Not done: a change board of several approvers (item 6 of the audit), approval chains on requests, notifying a group's members, and the interface's own screens beyond the home.

## 0.2.15

Rebuilt with Ferrum-Frontend 9e7190c, the design system as tuned after the landed build was reviewed. The left menu's icons are chosen so that none repeats on more than three rows and each fits its row; their drawings load beside the first page instead of inside it, so the page starts lighter; a row that scrolls sideways fades at the edge where there is more, in every browser and with reduced motion; a printed record leaves out empty fields and keeps its totals with the table; menus and popovers sit inside the page's landmarks for assistive technology; a selection bar folds what does not fit into More on a narrow screen. Nothing else changes.

## 0.2.14

The interface follows the upgraded design system, rebuilt with Ferrum-Frontend 76c4fad. Text uses the kit's type roles (nothing under 12px) and controls its height tokens; loading shows skeletons shaped like what is coming; empty, no matches, denied, offline and failed are told apart; status colours come from stored state ids. The interface check now runs the UI lint against an empty baseline. The home is rebuilt on the kit's work-home pattern: one page title, the main action as a button, queues with their counts, status at its natural width; its other own pages follow the same anatomy.

## 0.2.13

Rebuilt with Ferrum-Frontend 43d7779: the names of its models, fields and manifest in Arabic and Hindi (162 each in ui/src/locales/names, which the platform serves to every page of the workspace, so a record's labels, the launcher and the bar read in the person's language). Translated by the model, to be reviewed by native speakers.

## 0.2.12

Rebuilt with Ferrum-Frontend 046a3a2: the sentences its pages built in code (counts, dates, what a toast or a screen reader says) go through t() too, as whole sentences where code chose a word, and carry built-in Arabic and Hindi (17 words each in ui/src/locales, translated by the model and to be reviewed by native speakers).

## 0.2.11

The assistant knows what its records mean in its pages (contributes.shell.assistant): their states, what counts and where figures come from, with questions it suggests asking there.

## 0.2.10

Rebuilt with Ferrum-Frontend 389b2af: its own words carry built-in Arabic and Hindi (14 words each, ui/src/locales, translated by the model and to be reviewed by native speakers), fetched for the page's language only. The labels it keeps in objects, its dialogs, its page titles and the words it keeps in variables go through t() as well, and the names and sizes it shows as they are keep their order right to left. Its pages are drawn once their words are in, and its entry carries only the parts of the kit it uses.

## 0.2.9

Rebuilt with Ferrum-Frontend 1f5981d: an action's link, code or token shown once is kept in a dialog to copy, and on a page that reads right to left, English left untranslated keeps its own order. Its own words go through the kit's t() (14 places), so a workspace's own words for its language reach them, and Admin, Interface words lists them under it (dist/words.json).

## 0.2.8

Rebuilt with Ferrum-Frontend 8a1c2e7: a workspace's own words for its interface (Admin, Interface words) reach its pages as they load; an attachment field that holds a picture shows it; and a value another record already has is said so, where the form said the record had been changed by someone else.

## 0.2.7

Rebuilt with Ferrum-Frontend 9d80f4f: right to left, its pages mirror as they read (icons that point along the line, margins and alignment by the line's start and end, arrow keys along it), and the records pages' words are in Arabic and Hindi.

## 0.2.6

Rebuilt with Ferrum-Frontend 204b713: a new record's box whose default is 1 shows ticked, as it is saved.

## 0.2.5

Rebuilt with Ferrum-Frontend 6cfda39: an action's dialog says every refusal, the errors on what the action made (another record's rows) among them, and an action with parameters and a confirmation asks once.

## 0.2.4

What walking the desk found: a waiting request was listed as its number and status alone, and a change coming up without its date. The desk now names what each request asks for, who asked and when it is due, soonest first, and when each change starts.

## 0.2.3

Rebuilt with Ferrum-Frontend b39fffb: its pages show times on a person's own clock when they chose one on their Account page, while today and due dates stay on the workspace's day.

## 0.2.2

Rebuilt with Ferrum-Frontend d350579: its pages show times on the workspace's clock, naming the zone when it is not the browser's, a draft numbered on submit is headed as a draft, and a record of an app that is not installed says so.

## 0.2.1

Rebuilt with Ferrum-Frontend 20d08e5: a record page reads an empty number or check as the server does, so an action whose condition needs one shows, and a workspace's settings open as their one record.

## 0.2.0

Discovery, and the connector with Assets (FERRUM-ECOSYSTEM-003).

- `POST /api/app/itsm/discovery` takes what scanners, cloud inventories and agents find, from a
  Discovery Agent (a new role for a tool's account, which otherwise only reads items) or a
  Configuration Manager. A report has up to 500 items. Each item is matched in this order:
  1. the one its source reported under its key before;
  2. else the one with its serial number;
  3. else the one with its name, unless another source reports that one.

  Otherwise it is new, and Live. The source's type, serial number, location, environment and
  details are kept. The name, owner, criticality, status, notes and relations people set are left
  alone. `runs_on` adds that relation when missing, never one that loops. The answer counts what
  was created and updated, and says why each refused item was refused.
- Items their source has not reported for 7 days are marked not seen since their last day, and
  their owner is told (`itsm.missing`). They are never retired by themselves, and are cleared when
  reported again. The desk lists them.
- The connector app `itsm-assets` (package `itsm_assets`, shipped with IT Services, offered where
  Assets is installed too): an item names the fixed asset it is. It is found by serial number when
  none is named. The item shows who holds the asset, where, and when its warranty ends, kept as
  Assets changes them. An asset is one item's.
- Rebuilt with Ferrum-Frontend 7cebd29.

## 0.1.3

Rebuilt with Ferrum-Frontend ae13c69: in a workflow state that names what may change, the other fields show read-only, and the fields the state needs show required.

## 0.1.2

Rebuilt with Ferrum-Frontend daeadda: after an action runs, a record page shows what the action said it did rather than only that it is done.

## 0.1.1

Rebuilt with Ferrum-Frontend 89b7cc7: a field's label names its control for assistive technology, and a record whose title is a link shows that record's title, not its id.

## 0.1.0

IT service management (FERRUM-ECOSYSTEM-002, FERRUM-ECOSYSTEM-003).

- Configuration items with their relations; dependencies that never loop.
- A service catalog: requests due their offering's hours, approved by a Change Manager other than
  who asked when the offering needs it; requesters see their own.
- Incidents by the impact and urgency matrix, their targets, major incidents and breaches.
- Problems with workarounds and root causes, resolving their incidents.
- Changes: standard, normal and emergency; impact; freezes; no two approved on one item at once;
  decided by someone other than who raised them.
- Its own interface at `/itsm/`: the desk.
