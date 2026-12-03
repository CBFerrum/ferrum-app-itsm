<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg">
  <img alt="Ferrum IT Services: incidents, requests, problems, changes and the configuration database" src="docs/assets/banner-light.svg" width="100%">
</picture>

<br>

[![Version](https://img.shields.io/badge/version-0.10.0-0369a1?style=flat-square)](CHANGELOG.md)
[![Licence: AGPL-3.0](https://img.shields.io/badge/licence-AGPL--3.0-blue?style=flat-square)](LICENSE)
[![Ferrum platform](https://img.shields.io/badge/runs%20on-Ferrum-2f5bea?style=flat-square)](https://github.com/CBFerrum/Ferrum)
![Rust](https://img.shields.io/badge/Rust-server-b7410e?style=flat-square&logo=rust)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-data-336791?style=flat-square&logo=postgresql&logoColor=white)
![React](https://img.shields.io/badge/React%20%2B%20TypeScript-interface-149eca?style=flat-square&logo=react&logoColor=white)
![Tests](https://img.shields.io/badge/tests-12%20Rust%20%2B%2015%20UI%20files-16a34a?style=flat-square)

### Run IT the way ITIL describes it: know what you run, fix what breaks, change it safely.

Ferrum IT Services is for IT teams that handle incidents in a shared mailbox, requests in a spreadsheet and changes in
meetings. It joins a configuration database, a service catalog, incident, problem and change management and a
self-service portal in one open-source app, on the same data as the rest of your business.

[💡 Why](#-why-it-services) · [📸 Screenshots](#-screenshots) · [✨ Features](#-features) · [📊 Compare](#-how-it-compares) · [📍 Roadmap](#-roadmap) · [🚀 Install](#-install) · [🔧 Develop](#-develop)

</div>

## 💡 Why IT Services

- 🗺️ **Know what depends on what.** Configuration items with classes, typed relations and an impact route that walks
  a failure to everything it reaches, never looping back to the item itself.
- 🎚️ **Priority by matrix, targets by clock.** Impact and urgency give the priority through records you edit, and the
  priority gives response and resolution times counted in working hours, paused while you wait for the caller.
- 🚦 **Changes with a real board.** N of M approvals, a smaller group for emergencies, one more look for high risk,
  nobody for a standard change from an approved template. Calendars, collisions and freezes are checked for you.
- 🛍️ **A catalog that asks the right questions.** Each item has its own form, approvers and fulfilment tasks.
- 🔌 **Discovery in, nothing overwritten.** Scanners and cloud inventories report to an API; what people keep is left alone.
- 🏠 **Self-hosted and open source.** AGPL-3.0, on your own server and database, with no per-agent fee.
- 🌍 **Arabic and Hindi** words and right-to-left layout, beside English.

## 🎯 At a glance

| | |
|---|---|
| **Version** | 0.14.0 (platform `>=0.4.0, <0.5`) |
| **Kind** | Own interface at `/itsm/` (the desk, change flow and calendar, problems, major incidents, catalog, configuration items), plus generic records screens; a portal for employees |
| **What it adds** | 34 entities (23 main, 11 child tables), 6 roles, 6 reports, 3 message templates, 8 notification automations, 1 approval policy per change and request, 1 menu module |
| **Dashboards** | ITSM service (with Studio): open incidents, resolution targets missed, major incidents open, open incidents by priority, incidents opened by week, changes by state, requests by category; filtered by group, shared with the Service Desk and Change Managers, shown on the desk |
| **Depends on** | Ferrum core only |
| **Works with** | Assets (connector `itsm-assets`), Telecom (connector `itsm-telecom`), Forms (connector `itsm-forms`), HR (connector `itsm-hr`), the platform's calendars, targets and approvals, discovery tools |
| **Languages** | English, Arabic (right to left), Hindi; a workspace can change any interface word |
| **Tests** | 12 Rust tests (eleven walk an IT department's scenarios) and 15 interface test files |
| **Licence** | AGPL-3.0-only |

## 📸 Screenshots

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-home-dark.webp">
  <img alt="IT Services desk" src="docs/assets/screens/itsm-home-light.webp" width="100%">
</picture>

**🛠️ The desk**<br><sub>See your queue and your team's, what waits for your decision, targets in trouble and any major incident.</sub>

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-incident-list-dark.webp"><img alt="Incidents" src="docs/assets/screens/itsm-incident-list-light.webp"></picture>
<p><b>🚨 Incidents</b><br><sub>Browse, search and filter incidents by priority, group and state.</sub></p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-incident-detail-dark.webp"><img alt="Incident record" src="docs/assets/screens/itsm-incident-detail-light.webp"></picture>
<p><b>🔎 Incident record</b><br><sub>Work one incident: caller, priority, targets, notes and the item it hit.</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-request-list-dark.webp"><img alt="Requests" src="docs/assets/screens/itsm-request-list-light.webp"></picture>
<p><b>📨 Requests</b><br><sub>See requests from the service catalog and who each waits for.</sub></p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-service-offering-list-dark.webp"><img alt="Service catalog" src="docs/assets/screens/itsm-service-offering-list-light.webp"></picture>
<p><b>🛍️ Service catalog</b><br><sub>Keep the things people can ask IT for, with their approvals and fulfilment times.</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-change-list-dark.webp"><img alt="Changes" src="docs/assets/screens/itsm-change-list-light.webp"></picture>
<p><b>🚦 Changes</b><br><sub>See planned changes and what is waiting for approval.</sub></p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-configuration-item-list-dark.webp"><img alt="Configuration items" src="docs/assets/screens/itsm-configuration-item-list-light.webp"></picture>
<p><b>🗺️ Configuration items</b><br><sub>Browse what IT runs, its class, environment and criticality.</sub></p>
</td>
</tr>
</table>

<table>
<tr>
<td align="center" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-home-phone-dark.webp"><img alt="Desk on a phone" src="docs/assets/screens/itsm-home-phone-light.webp" width="260"></picture>
<p><b>📱 Desk on a phone</b></p>
</td>
<td align="center" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/itsm-incident-list-phone-dark.webp"><img alt="Incidents on a phone" src="docs/assets/screens/itsm-incident-list-phone-light.webp" width="260"></picture>
<p><b>📱 Incidents on a phone</b></p>
</td>
</tr>
</table>

## ✨ Features

### 🗺️ Configuration items

- **Configuration Item.** Something IT runs: name, class, type (Business Service, Application, Server, Database,
  Network Device, Laptop, Other), status (Planned, Live, Retired), environment (Production, Staging, Test,
  Development), criticality (Low to Critical), owner, serial number, location and notes.
- **Classes.** A class declares the attributes its items carry (text, number, date, yes or no, or a choice, each
  required or not). Values are checked when the item is saved. Seven classes ship.
- **Relations.** An item depends on, runs on or connects to others, by a relation type. Four types ship (Depends On,
  Runs On, Part Of, Connects To), each with its inverse and where a failure flows: to the item, to the target or nowhere.
- **No loops.** A relation that carries a failure never comes round to the item itself, however far.
- **Impact route.** What a failure of an item reaches, as a tree by ring, to a depth the settings give.
- **Subscribers.** Who is told when a major incident hits the service.
- **Where it stands.** The item's page shows its attributes, relations both ways, the impact tree, and the incidents and changes on it.

### 🔌 Discovery

- **Sources first.** A Configuration Manager registers each tool's source under Discovery Sources (its name, a
  priority, the days until an item it no longer reports is not seen, and whether such an item is flagged or retired) and
  may switch it off. A report from a name with no record, or from a source switched off, is refused.
- **Intake.** Scanners, cloud inventories and agents report to `POST /api/app/itsm/discovery` with the API key of a
  Discovery Agent: `{"source", "items": [{"key", "name", "type", "serial_number", "location", "environment", "details", "runs_on", "depends_on", "connects_to"}]}`,
  up to 500 at a time, under an `Idempotency-Key` so a report sent again does nothing twice. The route only calls the
  source's operation `itsm.discovery_source.report_item`, once per item; an agent calls the same operation itself.
- **Matching.** By the key the source used before, else the serial number, else the name. An item another source
  reports is taken only by a stronger source (a lower priority number). Otherwise the item is new and Live.
- **What it never touches.** The name, owner, criticality, status, notes and relations people set.
- **Relations.** `runs_on`, `depends_on` and `connects_to` add that relation once, to another item of the same source
  (one later in the report is linked on a second pass), never one that loops. Each item refused says why.
- **Not seen.** An item its source has not reported for the source's days (7 unless it says otherwise) is marked not seen
  since its last day, and its owner is told (a notification kind); retired as well where the source says Retire.
- **Not built.** Ready-made descriptions for named cloud, directory or device-management products, and a screen of
  refused duplicates (a refusal goes back to the tool).
- **Outside inventory.** A connection described as `itsm_inventory` pulls an outside inventory hourly.

### 🧾 Assets (with the Assets app)

- **Connector app `itsm-assets`.** An item names the fixed asset it is. It is found by serial number when none is named,
  and shows who holds it, where, and when its warranty ends, kept as Assets changes them. An asset is one item's.

### 📣 Paging a group

- **Page the Group** on a New or In Progress incident (Service Desk or a Change Manager) sends every member of its
  assignment group a page: in the app as the notification kind "Pages for incidents of your groups" (a push unless a
  person chooses otherwise), and by text where a text channel is on and the group's on-call roster gives them a number.
  Paged again within a minute is refused. The incident keeps when it was last paged.
- **A major incident pages its group once** when it becomes major (declared, or a P1 on a critical item).

### ✉️ Mail, text and chat intake

No code of IT Services: a Comms Manager makes an inbound route (Comms 0.14, Administration, Inbound Routes) whose target is
`itsm.incident.create`. For mail: `{channel: Email, address: it@…, target_entity: Incident, operation: create, mapping:
{title: subject, description: text_content, caller_email: sender, caller_name: sender_name}}`. For texts: `{channel: Text,
target_entity: Incident, operation: create, mapping: {title: "=Text message", description: text_content, caller_phone:
sender}}`. The same mail arriving twice opens one incident; the route runs with the rights of who saved it.

### 📟 Paging by a call (with the Telecom app)

- **Connector app `itsm-telecom`.** Each assignment group has a roster (Configuration Manager: On-Call Roster): who is
  called, at what number, in what order. **Call the On-Call Engineer** on an incident calls the first person, reads the
  incident out and asks for 1 to take it or 2 to pass it on. A 1 takes the incident through **Take It** (In Progress, the
  person its assignee when it had none), once; a 2, no answer, busy or a failed call calls the next person, and when the
  roster has no more the incident says **Nobody Left**. A call played by Telecom's simulator counts only in a sandbox.
  Not built: schedules by day and week, and escalating by time.

### 😊 Satisfaction surveys (with the Forms app)

- **Connector app `itsm-forms`.** Name a published Forms survey with a CSAT metric under IT Services Settings
  (Satisfaction Survey). When an incident is resolved, its caller is invited to it by mail, once per resolution: an
  incident reopened and resolved again is asked again. The score the caller gives comes back from Forms and is kept on
  the incident (Satisfaction); a later answer replaces an earlier one, an older one never does. A survey Forms refuses (not
  published, the person asked lately) never stops the resolution. No answer and no name crosses over: only the score.

### 📡 Monitoring alerts

- **Connection `itsm_monitoring_alerts`** (Administration, Connections; offered turned off). Give the monitor its inbound
  address and its token as the Authorization header. Each alert in a webhook (Alertmanager's shape; the pointers are data
  a workspace edits for another monitor) opens one incident titled by the alert's name, with its summary, High impact and
  urgency, its priority from the matrix. The same alert again opens no second incident; an alert without a name opens
  nothing; a wrong token is refused. A resolved alert changes nothing: people resolve incidents.

### 💬 Chat

- **A major incident is posted to the team's chat**, once, when it becomes major: its number, priority and title, and a
  link to open it. IT Services Settings name the chat connection (`chat_slack` or `chat_teams`, Comms' descriptions taken
  up under Administration, Connections), the Slack channel's id, and the workspace's https address the link starts with.
  Two automations ship (one per connection, made once; a workspace edits or switches them off under Automations). Empty
  settings post nothing.

### 🧑‍💼 The caller in HR (with the HR app)

- **Connector app `itsm-hr`.** On a major incident's page and a catalog request's page, under the caller, a card shows the
  caller as HR knows them: name, department, designation and "Manager: …". It is read through HR's own operations as the
  person looking, when the page opens: a person HR's directory does not answer, or a caller HR does not know, sees no card.
  Nothing of HR is copied onto incidents or requests.

### 🚨 Incidents

- **Incident** (`INC-2026-00001`). Title, description, caller (the person raising it when left empty, or the name and
  contact of someone outside), who reported it if another, category and subcategory, business service and the item affected.
- **Priority by matrix.** Impact and urgency (High, Medium, Low) give P1 to P4 through the Priority Matrix records, seeded
  with the usual values: P1 15 minutes to respond and 4 hours to resolve, P2 1 and 8 hours, P3 4 and 24, P4 8 and 72.
- **Targets on the platform's clock.** Response and resolution are service targets on the working calendar `itsm_hours`,
  paused while the incident is Awaiting Caller, with each breach recorded once. The calendar is made on first use as every
  hour of every day in UTC; an administrator edits it under Admin, Calendars.
- **States.** New, In Progress, On Hold, Awaiting Caller, Resolved, Closed.
- **Resolve.** A resolved incident says how. The caller may confirm it or, for the days the settings give, reopen it.
- **Assignment.** An assignment group and an assignee who must be one of its members.
- **Links.** To a problem and to a change.
- **Major incidents.** A P1 on a critical item is major. A manager declares one with a communication plan and sends
  updates; the screen shows who will be told (the subscribers of the incident's business service) and how the message reads, before it goes.
  A next-update time and a manager are kept, and the manager is reminded when the next update falls due; ending it sends a
  resolved message. The wording is a message template a workspace edits. Its bridge (where the people working it meet,
  an https address) is shown on its page.
- **Post-incident review.** A resolved major incident starts its one review: what happened and when, the root cause, what
  went well, what to improve, and actions with an owner and a day.
- **Suggestions.** Known errors that fit what someone is typing appear beside the title, the catalog's search and a request's free text.

### 🛍️ Service catalog and requests

- **Service Offering.** What people may ask IT for: name, description, business service, response and fulfilment
  hours, a fulfilment group and whether it needs approval.
- **Questions of its own.** Each offering asks questions (label, answer kind of text, number, date, yes or no or a choice,
  required or not) and can show a question only when an earlier one has a given answer.
- **Catalog Request** (`REQ-2026-00001`). Carries the answers, checked on the server against its item and shown with
  their labels. States: Submitted, Approved, Awaiting Caller, Rejected, Fulfilled, Cancelled.
- **Approval.** An offering can name an approver group and how many of its members must approve (N of M), by the
  platform's approvals with reminders. Never the person who asked. A rejection says why.
- **Fulfilment tasks.** An offering lists steps for groups, run in order or at once. A request gets a task per step once
  approved and is fulfilled when they are done.
- **Targets.** Response and fulfilment times are the item's hours, working time on `itsm_hours`. Tasks have targets too.

### 🧯 Problems and known errors

- **Problem** (`PRB-2026-00001`). The cause behind incidents, which link to it. States: Open, Known Error, Resolved, Closed.
- **Known error.** A workaround is kept on the problem. Marked visible, it is published to the desk's search and to
  the portal's suggestions.
- **Resolving.** A resolved problem says its root cause and offers to resolve the incidents still open under it, or
  does so automatically, as the settings say.

### 🚦 Changes

- **Change** (`CHG-2026-00001`). Title, type, item and affected services and items, kind (Standard, Normal,
  Emergency), planned start and end, change plan, back-out plan and test plan.
- **Change types.** Each type has a path: Pre-approved, Board or Emergency. Three ship: Standard, Normal and Emergency.
- **Risk questionnaire.** Five seeded questions, each answer scoring. Risk and impact add up against thresholds in the
  settings. The score is shown while the form is filled, so what is shown is what saving keeps.
- **Approval.** By the platform's approval policy: N of the members of a board for a normal change (up to five), a
  smaller group for an emergency (reviewed afterwards), one more look for a high-risk change, and nobody for a standard
  change from an approved template. Reminders after 24 hours and escalation. The setting Who Approves a Change chooses the
  board (where a new workspace starts) or one Change Manager other than who raised the change.
- **Templates.** A change done the same way each time, with its plans. Once a Change Manager approves a template, a change
  raised from it on a Pre-approved type needs no further approval. A template's approval can be withdrawn.
- **Change calendar.** Scheduled changes by window as a month or a list, flagging collisions with another change on one of the same
  items or services. Filter by a service or item.
- **Freezes.** A time no normal change is scheduled in; emergencies only. The settings refuse or warn.
- **Statuses.** Draft, Submitted, Approved, Implemented, Closed, Rejected, Failed.
- **Review.** After implementation, a review with an outcome (Successful, Successful with Issues, Failed). A failed change can open an incident.
- **Releases** (`REL-2026-00001`). Changes that go out together, with a deployment plan, rollback plan and window. Changes
  join and leave while it is planned or scheduled (one release each); a Change Manager schedules it, marks it deployed
  once every change in it is implemented, rolls it back with why, or cancels it. The change's page and the calendar name
  its release. Builds and environments are not tracked, and a release has no approval of its own.

### 📝 Notes and conversations

- **Work notes** (staff only) and **comments** (the caller sees them) on an incident, request, problem or change, with author
  and time, in order.
- **Correct, never rewrite.** An author may correct a note for the minutes the settings give; then it is final and only an
  administrator deletes it.

### 🙋 Self-service

- **IT Self Service role.** For employees or people outside, given by an administrator, for the portal. They report
  incidents, ask from the catalog, follow their own records with the comments meant for them, comment, and confirm or reopen a resolution.
  Records are theirs by the caller field. Confirming or reopening changes the incident, so only its caller or the desk does it.
- **Requester role.** Asks for things in the catalog and follows them.
- **What a portal person sees.** Offerings, categories, published known errors and their own records. What a role may not
  read is left out and said, not failed.

### 👥 Groups, categories and settings

- **Group.** A team that works incidents and requests, with its lead and members. Two boards ship: Change Board and Emergency Change Board.
- **Category.** Hardware, Software, Network and Access with subcategories such as Laptop, Printer, VPN and Account and Password.
- **Settings.** Minutes a note can be corrected, days a caller may reopen, whether changes use the board or a single manager,
  whether a freeze refuses or warns, the scores at which risk is medium and high, the depth of the impact route, and whether a resolved problem resolves its incidents or offers to.

### 🔔 Notifications

Eight automations are made once for a workspace (the eighth, the major incident's update reminder, once more for one made
earlier): callers told of an incident or request received, an incident resolved, a
request done and a comment meant for them, and an assignee told of an assignment. Edit their wording and conditions under
Automations. Item owners are told when discovery no longer finds their item.

### 📊 Reports

| Report | What it shows |
|---|---|
| **Open Incidents** | By priority, assignment group, category, assignee or age |
| **Target Compliance** | Response and resolution met or missed, by priority, group or category |
| **Mean Time to Resolve** | Elapsed hours from opened to resolved |
| **Requests by Catalogue Item** | What people ask for most |
| **Change Success** | Changes by type and outcome |
| **Change Calendar** | Scheduled changes with their release, collisions and freezes |

**Dashboard (with Studio).** ITSM service: open incidents, resolution targets missed in the last 30 days, major incidents open,
open incidents by priority, incidents opened by week, changes by state and open requests by category, filtered by
assignment group. It arrives when Studio is installed, is shared with the Service Desk and Change Managers, and shows at the
foot of the desk as "Service at a glance" to whoever may open it.

A report groups, filters and shows only fields you may read: a grouping you cannot read is refused, a default you
cannot read falls back to the next you can, and a column you cannot read is left out.

### 🔐 Roles

- **Service Desk.** Works incidents, requests and tasks, and records problems and known errors.
- **Change Manager.** Approves or rejects changes and requests, and sets freezes, types, templates and questions.
- **Configuration Manager.** Keeps the items, classes, relation types, catalog, groups, categories, matrix and settings.
- **Requester, IT Self Service.** See above.
- **Discovery Agent.** A tool's account: reads sources and reports through its source's one operation; it cannot change a source.

### 🔒 Personal data

- **What an erasure blanks.** A caller's address, name and phone on their incidents and catalog requests, the copy of
  their address on notes, and their row as a subscriber of a service (no one else's). Asked by phone number, the
  records with that number are theirs too; a name alone only lists records as possibly theirs.
- **What it keeps.** Staff addresses (assignees, note authors, group members) are work records, moved by a handover.

## 🧭 How it works

```mermaid
flowchart LR
    CALLER["Caller"] --> INC["Incident"]
    INC -->|"impact and urgency"| PRI["Priority P1 to P4"]
    PRI --> TGT["Response and resolution targets"]
    INC -->|"P1 on a critical item"| MAJ["Major incident"]
    INC --> PRB["Problem"]
    PRB -->|"workaround"| KE["Known error, in search"]
    PRB -->|"root cause fixed"| CHG["Change"]
    CHG -->|"board, freeze, calendar"| IMP["Implemented and reviewed"]
```

An incident gets its priority from the matrix and its clocks from the priority. Incidents that share a cause link to a
problem, whose workaround is offered to the next person who types something similar. A fix goes through a change.

```mermaid
flowchart TD
    DISC["Discovery tools and cloud inventories"] -->|"POST discovery"| CI["Configuration items"]
    ASSET["Assets app"] -->|"serial number"| CI
    CI -->|"impact route"| INC["Incidents and changes"]
    CAT["Service catalog"] --> REQ["Requests, approvals, tasks"]
    REQ --> CI
    PORTAL["Employee portal"] --> INC
    PORTAL --> REQ
```

The configuration items are what everything else points at: an incident names the item it hit, a change lists the items
it affects, and the impact route shows who is hit.

## 🧱 Data model

| Entity | What it is | Key fields or states |
|---|---|---|
| **Incident** | Something broken | Number, caller, category, item, impact, urgency, priority, major, status, targets, group, assignee |
| **Catalog Request** | A request from the catalog | Offering, caller, answers, status, group, targets |
| **Request Task** | One step of fulfilling a request | Step, group, status (Waiting, Open, Done), target |
| **Problem** | The cause behind incidents | Status, workaround, root cause |
| **Post-Incident Review** | What a major incident taught | Incident, status, root cause, actions with owners |
| **Known Error** | A workaround as the desk finds it | Problem, service, symptoms, workaround |
| **Change** | A change to something IT runs | Type, kind, risk, impact, window, plans, status, route, review, release |
| **Release** | Changes that go out together | Plans, window, status (Planning, Scheduled, Deployed, Rolled Back, Cancelled) |
| **Change Type, Change Template, Risk Question, Change Freeze** | How changes are classified and checked | Path, quorum, scores, window |
| **Configuration Item** | Something IT runs | Class, type, status, environment, criticality, relations, discovery source |
| **Discovery Source** | A tool that reports items | Name, active, priority, days until not seen, flag or retire |
| **CI Class, Relation Type** | What items are and how they relate | Attributes, inverse, where a failure flows |
| **Service Offering** | A catalog item | Questions, approval, fulfilment steps |
| **IT Note** | A work note or comment | Visibility, author, posted at |
| **Group, Category, Priority Matrix** | Who and what | Members, parent, priority and times |
| **IT Services Settings** | Workspace settings | See Settings above |
| Child tables | Attributes, relations, subscribers, questions, answers, steps, choices, change answers, change items, group members | |

| Role | What it can do |
|---|---|
| **Service Desk** | Incidents, requests, tasks, problems, known errors, post-incident reviews, notes |
| **Change Manager** | Changes, releases, types, templates, freezes, request approvals |
| **Configuration Manager** | Items, discovery sources, classes, relations, catalog, groups, categories, matrix and settings |
| **Requester** | Asks from the catalog and follows their requests |
| **IT Self Service** | Portal: own incidents and requests, comments, confirm or reopen |
| **Discovery Agent** | Reports to the discovery intake as a registered source |

Reports: six, listed under Features. Print formats: none ship. Messages: three major-incident messages.

## 🔌 Integrations

| With | How | Needs |
|---|---|---|
| **Discovery tools** | Network scanners, cloud inventories and agents post what they find to the intake | A registered source and a Discovery Agent API key |
| **Monitoring alerts** | A monitor posts its alerts (Alertmanager's webhook shape) to a connection's inbound address; each alert opens one incident | The connection `itsm_monitoring_alerts` taken up, with a token |
| **Outside inventory** | A described connection pulls items hourly | The inventory's API and a key |
| **Assets** (`itsm-assets`) | An item is a fixed asset: custodian, location and warranty kept as Assets changes them | Assets and ERP installed |
| **Telecom** (`itsm-telecom`) | The on-call roster is called, one call at a time, until someone presses 1 | Telecom installed; a sender for calls |
| **Forms** (`itsm-forms`) | A resolved incident's caller is asked by a CSAT survey; the score is kept on the incident | Forms installed; a published survey named in the settings |
| **Paging** | Page the Group: every member of the assignment group in the app, as a push by default, and by text where they have a number on the roster; once when an incident becomes major | Platform messages; a text channel for texts |
| **Email intake** | A Comms Manager's inbound route turns a mail (or a text) to an address into an incident | Comms 0.14 installed |
| **Chat** | A major incident is posted once to a Slack or Teams channel with a link to open it | Comms' connection `chat_slack` or `chat_teams` taken up; the settings name it and the workspace's https address |
| **HR** (`itsm-hr`) | An incident's or a request's caller shown as HR knows them (name, department, designation, manager), read with the viewer's own rights; nothing copied | HR 0.26 installed; the viewer may read HR's directory |
| **Platform calendars and service targets** | `itsm_hours` and the targets of incidents, requests and tasks | Platform |
| **Platform approvals** | Change board and request approver groups, reminders and escalation | Platform |
| **Notifications and automations** | Eight shipped automations, editable | Platform; mail for email |
| **Portal** | IT Self Service people use the catalog and follow requests | Portal switched on |
| **MCP** | AI agents work with the records and press every action through the gate, each with its contract, under each person's permissions | Platform's MCP server |

## 📊 How it compares

Compared with ServiceNow ITSM, Jira Service Management, Freshservice, ManageEngine ServiceDesk Plus and GLPI (open source).

| Capability | Ferrum IT Services | ServiceNow | Jira Service Mgmt | Freshservice | ServiceDesk Plus | GLPI |
|---|:-:|:-:|:-:|:-:|:-:|:-:|
| Incidents with caller, group, category and service | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Editable impact and urgency priority matrix | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Targets in working hours, paused while waiting | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Work notes and customer-visible comments | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Email and chat intake | 🟡⁹ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Employee self-service portal | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Service catalog with its own forms | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Catalog approvals by group, with tasks | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Known errors suggested while typing | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Problem management with workaround and root cause | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Major incident with communication plan | 🟡¹ | ✅ | ✅ | ✅ | 🟡 | ❌ |
| Change approval by board, N of M | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Emergency path and review afterwards | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Risk questionnaire sets change risk | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| Change calendar with collisions and freezes | ✅ | ✅ | 🟡 | ✅ | 🟡 | 🟡 |
| Change templates and standard changes | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Release management | 🟡⁷ | ✅ | 🟡 | ✅ | ✅ | ❌ |
| Configuration database with classes and relations | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Impact route through relations | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Discovery of devices | 🟡² | ✅ | 🟡 | ✅ | ✅ | ✅ |
| On-call schedules and paging | 🟡⁸ | ✅ | ✅ | 🟡 | ❌ | ❌ |
| Monitoring alerts open incidents | ✅ | ✅ | ✅ | ✅ | 🟡 | ❌ |
| Customer satisfaction survey | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Virtual agent and AI summaries | ❌ | ✅ | ✅ | ✅ | ✅ | ❌ |
| Chat-ops in Slack or Teams | 🟡¹⁰ | ✅ | ✅ | ✅ | ✅ | ❌ |
| Native mobile app | ❌ | ✅ | ✅ | ✅ | ✅ | ❌ |
| Reports and dashboards | ✅³ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Custom fields and workflows without code | 🟡⁴ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Same data set as assets, HR, accounting and ERP | 🟡⁵ | ✅ | 🟡 | 🟡 | 🟡 | 🟡 |
| Self-hosted | ✅ | ❌ | ✅⁶ | ❌ | ✅ | ✅ |
| Open source | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ |
| No per-agent subscription | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ |

¹ A manager declares it with its bridge, sends updates to the service's subscribers, is reminded when the next is due, ends it and reviews it afterwards. The call or channel is not opened by itself, and only the service's subscribers are told (no stakeholder groups, no public status page).
² Tools report to an intake as registered sources, with priority between them and retirement when not seen; the app does not scan networks or read cloud accounts itself, and ships no description of a named product.
³ Six reports and, with Studio, the dashboard ITSM service (three cards, four charts, a group filter), each figure read with the viewer's own rights.
⁴ Fields, rules and automations are added in Studio; the lifecycle states are fixed.
⁵ Items can be linked to fixed assets with the Assets app. With the HR app, an incident or request shows its caller's name, department, designation and manager as HR knows them, only to a person HR's directory answers (read as that person when the page opens; nothing of HR is stored in IT Services). Accounting and ERP are not linked yet.
⁶ Jira Service Management Data Center is self-managed.
⁷ Releases group, schedule, deploy and roll back changes; builds and environments are not tracked.
⁸ Any incident's group can be paged in the app (a push) and by text. With Telecom installed, an assignment group's roster is called in order, one phone call at a time, until someone presses 1; there are no schedules by day or week yet.
⁹ A mail or a text to an address of the workspace opens an incident through a Comms inbound route (Comms 0.14); there is no intake screen of IT Services' own.
¹⁰ A major incident is posted to a Slack or Teams channel with a link to open it (Comms' chat connections); taking it from the chat waits on the platform's answers from chat.

### 🏆 Where IT Services stands out

- 🔌 **Discovery that never overwrites** what people keep, with matching by key, serial number and name.
- 🚦 **A change board built from the platform's approvals**: N of M, emergency path, high-risk second look, reminders and escalation.
- 🗺️ **Loop-free impact route** through typed relations that say where a failure flows.
- 🛍️ **Catalog items that ask their own questions** with conditional questions, approvals and tasks.
- ⏱️ **Targets on working calendars** you edit, with breach recorded once.
- 🏠 **Self-hosted, open source and no per-agent fee**, with MCP access for AI agents under each person's permissions.

### 🚧 Where the leaders are still ahead

- 📬 **Email and chat intake** into incidents and requests.
- 🛰️ **Discovery, monitoring and event management** that find things and open incidents by themselves.
- 📟 **On-call schedules** by day and week (paging by a phone call is built; who is on call is the roster's order).
- 🤖 **AI**: virtual agents, summaries and suggested resolutions.
- 📱 **Native apps, chat-ops and satisfaction surveys.**
- 📦 **Builds and environments in release management**, and years of marketplace integrations.

> [!NOTE]
> Leader columns are from public product information as of November 2026 and may change.

## 📍 Roadmap

### ✅ Recently shipped

- [x] **0.10.0.** Page the on-call engineer by a phone call through Telecom; pressing 1 takes the incident, and Take It is an action of its own.
- [x] **0.9.0.** Releases: changes grouped, scheduled, deployed once implemented, rolled back with why; the calendar names the release.
- [x] **0.8.0.** A major incident's bridge, a reminder when its next update falls due, and its post-incident review.
- [x] **0.7.0.** Discovery through one declared operation from registered sources: priority between sources, depends-on and connects-to, retire when not seen.
- [x] **0.6.3.** Every action says what it promises (an agent calls each through the gate under a key); a caller's and a subscriber's data is declared, so an erasure reaches them.
- [x] **0.6.2.** Reports group, filter and show only what you may read; a default you cannot read falls back to one you can.
- [x] **0.6.1.** Confirming or rejecting a resolution needs the right to change the incident: its caller (the portal rule names both) or the desk.
- [x] **0.6.0.** Upkeep runs one workspace at a time, on whichever replica is free; needs Ferrum 0.4.0.
- [x] **0.5.1.** The interface starts through the frontend's `mountApp`, rebuilt with the current Ferrum-Frontend.
- [x] **0.4.2.** Fixes from the first browser walk: a refused save moves to the first field in error with a linked summary; a board with too few members is said plainly.
- [x] **0.4.1.** The interface's own screens: the desk, the change flow and calendar, problems, the major incident's messages, the catalog and configuration items with the impact walk.
- [x] **0.4.0.** The change board, known errors published to search and the portal, major incident communication, catalog approver groups and fulfilment tasks, item classes, relation types and the impact route.
- [x] **0.3.0.** Callers, groups and categories, the priority matrix, work notes and comments, targets on the platform's clock, employee self-service, catalog questions, notifications and reports.
- [x] **0.2.0.** Discovery intake and the `itsm-assets` connector.
- [x] **0.2.15 to 0.2.13.** The tuned design system, the redesigned interface, names in Arabic and Hindi.

### 🔜 Next up

- [ ] **Email and chat intake** into incidents and requests, with mail replies becoming comments.
- [ ] **Helpdesk tickets raised as incidents**, so one customer problem is not typed twice.
- [ ] **Satisfaction survey** after an incident or request.
- [ ] **Alert and monitoring intake** that opens or updates one incident per alert.
- [ ] **On-call schedules** by day and week, with escalation by time.
- [ ] **Tell an assignment group's members** when an incident is assigned to the group.

### 🔭 Later

**Incidents**
- [ ] Stakeholder groups for a major incident, and its call or channel opened by itself.
- [ ] A major incident's message shown as the workspace edited it, not as the package ships it.
- [ ] Child and duplicate incidents, with a parent major incident closing its children.
- [ ] Auto-close of resolved incidents after some days.

**Requests**
- [ ] Approval chains on requests beyond one group.
- [ ] Tasks closed when a request is rejected.
- [ ] The employee as the caller by link rather than by address.

**Changes**
- [ ] Builds and environments beside a release.
- [ ] Conflicts across dependent items and services, not only the same one.

**Configuration**
- [ ] Scanning networks or reading cloud accounts directly.

**Platform**
- [ ] AI virtual agent and incident summaries.
- [ ] Chat-ops: raise and approve from Slack or Teams.
- [ ] Public status page and subscriber notices.
- [ ] Native mobile app.
- [ ] Dashboards.

## 🚀 Install

IT Services is a native Ferrum app, compiled into the Ferrum server. Workspace administrators install it from **Apps**
(`/store/`). It needs platform `>=0.4.0, <0.5` and nothing else. The connector `itsm-assets` is offered where Assets is
installed too.

1. Install IT Services.
2. Give people the roles: Service Desk, Change Manager and Configuration Manager. Give IT Self Service to employees for the portal.
3. Create groups (with leads and members) and check the categories and the Priority Matrix that ship. Edit the working calendar `itsm_hours` under Admin, Calendars.
4. Add members to the Change Board and Emergency Change Board groups, and choose the change approval setting.
5. Add configuration items, or register your discovery tool's source under Discovery Sources, create a Discovery Agent account, give it an API key and point the tool at `POST /api/app/itsm/discovery`.
6. Add service offerings with their questions, approvers and steps.
7. Edit the eight notification automations to your wording.

## 🔧 Develop

```bash
# server (needs a PostgreSQL role that is not a superuser, so row-level security applies)
export FERRUM_ITSM_TEST_DATABASE_URL=postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_test
export FERRUM_ITSM_ASSETS_TEST_DATABASE_URL=postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_assets_test
export FERRUM_ITSM_CHANGE_TEST_DATABASE_URL=postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_change_test
export FERRUM_ITSM_SERVICE_TEST_DATABASE_URL=postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_service_test
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The interface is built with Ferrum-Frontend, checked out next to this repository as `../ferrum/web`:

```bash
cd ui
npm run build       # writes ui/dist, which is committed and embedded by build.rs
npm run check
npm run typecheck
npm test
```

What the integration tests walk:

- `tests/itsm_it.rs`: an IT department: items and a loop refused, requests approved and fulfilled, incidents prioritised,
  resolved and breached, a problem resolving its incidents, changes through freezes and conflicts, who may do what, and discovery.
- `tests/desk_it.rs`: callers, groups, categories and the matrix, notes read by permission, targets on a calendar a
  workspace edits, the portal role, catalog questions, notifications and reports.
- `tests/voice_it.rs`: Telecom's simulator calling a group's roster in order: a press of 1 takes the incident once, a simulated press outside a sandbox takes nothing, no answer or a 2 calls the next person, and the last says nobody is left.
- `tests/change_it.rs`: the change board and a workspace upgraded from 0.3.
- `tests/service_it.rs`: problems, major incidents, catalog tasks and classes.
- `tests/assets_it.rs`: the connector with ERP and Assets.
- `tests/contracts_it.rs`, `tests/reports_it.rs`: every action's contract and erasure; reports by what the caller reads.
- `tests/discovery_it.rs`, `tests/major_it.rs`: discovery through the gate; a major incident's bridge, reminder and review.
- `tests/release_it.rs`: releases that group changes.

## 📂 Project layout

```text
app.yaml                      the manifest (roles, shell entries, notification, assistant notes)
connectors/assets/            the connector app that links items to fixed assets
connectors/telecom/           the connector app that pages the on-call engineer by a call
packages/itsm/                entities (itsm.yaml, desk.yaml), roles, approvals, seeds, messages, connection
packages/itsm_assets/         the link from an item to an asset
packages/itsm_telecom/        the on-call roster and the action that calls it
src/
  desk.rs                     catalog requests, incidents, problems, major incidents
  changes.rs                  routes, risk score, calendar, freezes, review
  cmdb.rs                     classes, relations and the impact route
  discovery.rs, assets.rs     discovery sources, their operation and intake; the Assets link
  releases.rs                 releases that group changes
  voice.rs, keys.rs           paging by a call: the roster's next person, what Telecom's events decide; IT Services' handle
  notes.rs, reports.rs, defaults.rs, automations.json
ui/src/                       the desk, change, calendar, problems, major, catalog, items; locales ar and hi
tests/                        integration tests against a real PostgreSQL
docs/PROVENANCE.md            where the design comes from
```

## 📜 Changelog

Every release is described in [CHANGELOG.md](CHANGELOG.md).

## 🤝 Contributing

Issues and pull requests are welcome at [github.com/CBFerrum/ferrum-app-itsm/issues](https://github.com/CBFerrum/ferrum-app-itsm/issues).
Run the checks in [Develop](#-develop) first.

## 📄 License

AGPL-3.0-only. See [LICENSE](LICENSE).

<div align="center">

<sub>Part of <a href="https://github.com/CBFerrum/Ferrum">Ferrum</a>, the open business platform · Made with 🦀 Rust and 🐘 PostgreSQL</sub>

</div>
