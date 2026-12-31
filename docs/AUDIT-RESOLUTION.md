# Audit resolution

Three outside reviews, the newest one first.

# The follow-up on accounts in parallel

A review of commit bfe7036, before the changes below. It found A1 to A10 again and four more:

| ID | Finding | Result | Test |
|---|---|---|---|
| B1 | The next copy opened before the answer about the one before was saved | Fixed. After a failed save, "Save again" saves and opens nothing | `parallel_signin_save_failure_keeps_second_copy_waiting` |
| B2 | An older list brought back a confirmation that had been taken back since | Fixed. With a backup, every account has to be confirmed again; "Wrong account" stays | `parallel_backup_fallback_requires_review_before_batch` |
| B3 | A copy opened from the menu bar without proof could open with the others before the list was read again | Fixed in the window, and the engine looks again before each start | `parallel_tray_unconfirmed_cannot_reenter_batch` |
| B4 | After an update of an app, copies that were not looked at yet could open with the others | Fixed, stricter than before. When the version, the maker, the kind or place of the installation, the system or RunApart's way of starting an app changes, every copy is opened by itself once and the person confirms its account again. "Look at them now" does that one after another | `parallel_stale_version_needs_individual_review`, `after_an_update_each_profile_is_looked_at_by_itself`, `what_changed_since_the_click_counts` |

It also shows that a folder check says nothing about the account. RunApart never says it does, and `a_shared_login_is_never_called_separate` holds that.

# The review of 0.3.1

Ten findings, A1 to A10, in commit c7b070f. All were reproduced with the reviewer's tests before anything was changed, and both control tests passed. The same twelve tests, and the ten of the first review, are in this repository now and pass. What they check was not changed.

| ID | Severity | Root cause | Fix | Test |
|---|---|---|---|---|
| A1 | High | That two entries named one folder was forgotten once one of them was gone | The conflict is kept with the entry. Brought back, it always gets a new folder, no confirmation and no check | `review31_conflict_survives_removing_first_claimant`, `no_order_of_steps_hands_one_login_to_another_copy` |
| A2 | High | Only the entry that was put aside was marked | The one that stays loses its confirmation too, also against archived and retired entries | `review31_active_and_archived_conflict_requires_reconfirmation`, `a_retired_entry_counts_as_a_claim` |
| A3 | High | The empty folder was made before the list was saved | A new folder name is saved together with the cleared entry. Either both or neither | `review31_failed_reset_cannot_reuse_confirmation`, `a_new_start_happens_whole_or_not_at_all` |
| A4 | High | Any valid JSON object counted as a list and could become the backup | The outer form is checked before reading and before keeping a backup | `review31_incomplete_list_cannot_replace_good_backup`, `nothing_replaces_the_last_good_backup` |
| A5 | High, rare | An answer did not say which files it was about | It carries a stamp of both files. If they changed since, nothing is done and the question is asked again | `review31_stale_recovery_does_not_replace_future_format`, `an_answer_to_an_older_question_changes_nothing` |
| A6 | Medium | Data and list were removed in two steps with nothing in between written down | The intention is saved first. The next start finishes or takes back | `review31_removal_error_preserves_data_or_commits_removal`, `a_removal_can_be_cut_short_anywhere` |
| A7 | Medium | Old rows were read with calls that end the program | They are read as typed values. Bad ones are kept in the file from before, good ones used | `review31_legacy_bad_row_enters_recovery_without_panicking`, `odd_rows_of_the_first_format_are_kept_and_good_ones_used` |
| A8 | High | A group of one was treated as a single click, which skips the checks | The intention travels with the request, and the engine looks again under the copy's lock | `review31_held_batch_rechecks_wrong_account`, `what_changed_since_the_click_counts` |
| A9 | Medium | Requests from the menu bar had no number | One counter and one register for both | `review31_tray_busy_must_not_consume_window_reply`, `a_start_from_the_menu_bar_has_one_result_too` |
| A10 | Medium | The line for signing in belonged to one request | It belongs to the app | `review31_two_batches_keep_one_sign_in_at_a_time`, `queue.rs` |

The review also asked for stand-ins that are told where to keep things the way each app is. They exist now, and with them `logins_of_different_apps_and_copies_never_meet` (seven logins at once, a restart, signing out of one) and `a_shared_login_is_never_called_separate`.

**Still open:** real accounts, Windows 10 and 11 on a desktop, screen readers by ear, and signing.

# The review of 0.3.0

An outside review of version 0.3.0 (commit af3901a, 30 December 2026) found ten defects that can be reproduced and listed more risks from reading the source. This is what was done in 0.3.1.

The ten failures were reproduced first, with the reviewer's own tests. The same tests pass now. Nothing they check was changed; one call in the setup lost an argument that no longer exists. Each has a permanent test here that also checks the reason.

## The ten defects

| ID | Severity | Root cause | Fix | Files | Test | Result | Remaining risk |
|---|---|---|---|---|---|---|---|
| 01 | High | A folder with anything in it counted as proof | Only what is new or changed since this start counts, in every folder. The result is kept with app version, system and way of starting. States: verified, unverified, needs review, failed | `process.rs`, `engine.rs`, `model.rs` | `old_files_do_not_count_as_a_check`, `only_changes_count_as_traces` | Pass | Shows that the folder is used, not which account is in it |
| 02 | High | The oldest of several matching processes was taken | Folder, program, number and start time must fit. More than one match, or an unknown program, is "Not sure" | `process.rs` | `two_programs_on_one_folder_are_never_guessed_between`, `another_program_on_the_folder_is_not_our_app` | Pass | None known |
| 03 | High | Any failed removal changed the button to "Delete permanently" | Try again or Keep it. Deleting for good only if the bin itself failed, as a separate question with app, name, size and a switch | `dialogs.rs`, `app.rs`, `error.rs` | `a_failed_removal_never_turns_into_deleting_for_good` | Pass | None known |
| 04 | High | The new format had no place for "archived" | Archived ones are kept as "put away". Lists already changed by 0.3.0 are compared one by one with the list it kept; newer changes win | `model.rs`, `store.rs` | `archived_ones_stay_away_and_reports_stay_known`, `an_upgrade_to_0_3_0_is_put_right_without_losing_newer_changes` | Pass | Works only while `profiles-before-0.3.json` is there |
| 05 | High | The list was read without checking it | Checked at every read and before every save. Contradicting entries are put aside with their data. A folder that another entry names is never removed | `model.rs`, `store.rs`, `engine.rs` | `entries_that_contradict_each_other_are_put_aside`, `an_entry_without_a_folder_of_its_own_only_loses_its_line` | Pass | Which account is in a doubly named folder has to be looked at |
| 06 | Medium | "No file" always meant a first start | A backup or folders of copies without a list lead to a question. Nothing is overwritten before the answer | `store.rs`, `accounts.rs` | `a_missing_list_is_not_a_first_start`, `folders_without_a_list_are_noticed` | Pass | The backup is one change older |
| 07 | Medium | Every read copied the damaged file | Reading never writes. The next change keeps each damaged file once, at most three | `store.rs` | `reading_never_writes_and_damage_is_kept_once` | Pass | None known |
| 08 | Medium | A copy without a known state was drawn as closed | It is "Checking". A failed look makes every row "Not sure", also the normal apps and the menu bar | `app.rs`, `accounts.rs`, `tray.rs` | `nothing_is_called_closed_before_it_was_looked_at` | Pass | None known |
| 09 | Medium | Only installed apps were listed | A group for apps that are missing or not trusted, with everything but Open | `accounts.rs` | `copies_stay_in_reach_when_their_app_is_gone` | Pass | None known |
| 10 | Medium | An answer did not say what it answered | Every answer carries the number of its request. Lists and looks also carry their age | `jobs.rs`, `app.rs` | `a_late_answer_leaves_other_dialogs_and_newer_words_alone`, `an_older_look_never_replaces_a_newer_one` | Pass | None known |

## Risks from reading the source

| Finding | Severity | What was done | Test or proof |
|---|---|---|---|
| Removal and opening checked before taking the lock | High | Lock first, then read the entry and the state again. A missing folder is never made anew by itself | `opening_and_removing_at_the_same_moment_never_mix`, `a_missing_folder_is_never_replaced_by_an_empty_one` |
| A failed focus started the app again | High | Never when the system refused. Only for an app with a hidden window that is known to hand over, and no second one stays | `a_hidden_window_is_asked_for_only_where_that_is_known_to_work`, tried with Claude and ChatGPT on Windows |
| Close could end an app by force, and success was assumed | High | Close only asks and tells what came of it. Ending is a question of its own and is confirmed | `closing_never_ends_a_program_by_force` |
| Antigravity: home folder and pretended SSH | High | Removed. Google describes one login per computer, so copies are paused | `antigravity_is_paused_and_no_trick_moves_its_login` |
| Sign-in: hints were lost, all copies opened at once, old reports dropped | High | The answer is saved. Next copy only after the one before. "Wrong account" stops. Old reports are back | `one_click_on_an_app_opens_a_new_copy`, `only_checked_and_confirmed_copies_open_together` |
| Making several copies: names outside the lock, results lost | Medium | Names under the lock. What was made stays and is used; the message says how many failed. With little memory opening stops | `many_requests_for_new_copies_at_once_get_different_names_and_folders`, `little_memory_and_half_made_batches_are_explained` |
| Two scans per round, old results over new ones, silent menu bar | Medium | One look for all, dropped if older, drawn only if different. The menu bar's failures appear in the window | See the measurements |
| Shortcuts kept the old name | Medium | They get the new one. On a Mac they also find a RunApart that was moved | `a_shortcut_follows_the_name_and_goes_with_the_copy` |
| Portable VS Code ignores the folders | Medium | Refused with the reason | `a_portable_editor_is_refused` |
| Tests accepted any failure as a refusal | Medium | The stand-in notes each start, and tests ask for the exact answer | `copies.rs` |
| Wording promised separate accounts | High | README, app and documents say what is seen and what is not | [Compatibility](COMPATIBILITY.md), [Known limits](KNOWN-LIMITATIONS.md) |

Found on the way and fixed: a crash in the middle of a removal could leave a folder where nobody looks for it (`a_removal_that_was_cut_short_is_undone`); a shortcut of a removed copy failed without a word; an editor's own helper was taken for the normal app (`the_normal_app_is_told_from_copies_and_from_doubts`); reading an app's version on Windows trusted a length written in that app.

## Numbers

| | |
|---|---|
| Defects from the review | 10 found, 10 fixed |
| Risks from the review | 11 looked at, 11 addressed. Two of them stay open in part: accounts, and signing |
| Found on the way | 4, all fixed |

| Tests | 0.3.0 | 0.3.1 |
|---|---|---|
| The reviewer's ten | 0 of 10 | 10 of 10 |
| macOS | 44 | 88 |
| Windows | 46 | 90 |

Measured on the same build machines, twice each, with twelve copies in the list and none open:

| | macOS, before | after | Windows, before | after |
|---|---|---|---|---|
| Processor time of the open window in 120 s | 3.5 and 2.6 s | 1.2 and 1.1 s | 89 and 87 s | 0.4 and 0.5 s |
| One round of watching | 16 and 19 ms | 12 and 8 ms | 21 and 22 ms | 13 and 11 ms |
| Looking for the apps again | 0.6 to 0.9 s | 0.10 to 0.16 s | 0.7 s | 0.002 s |
| Memory | 65 and 77 MB | 77 and 80 MB | 59 and 55 MB | 50 and 47 MB |

The Windows machine has no graphics card and draws everything with the processor, so the gain is much smaller on a normal computer. Memory on macOS went up a little.

## Still open

- **Real accounts were not tried.** Nobody signed in.
- Windows 10 and 11, Intel Macs, screen readers.
- Signing and notarization, which need certificates.
- A licence. Chosen since: MIT.

**Ready?** As a test version for people who look at the account before they use a window: yes. As a promise of separate accounts for client work: not before the first point is done.
