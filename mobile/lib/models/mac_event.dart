import 'dart:convert';

import '../connect/event_lines.dart';
import 'json.dart';
import 'later.dart';
import 'mac.dart';
import 'needs.dart';
import 'work.dart';

/// What the event stream tells.
sealed class MacEvent {
  const MacEvent();

  /// Null for a kind this app doesn't know. Throws when it can't be read.
  static MacEvent? from(RawEvent raw) {
    Json said() => jsonDecode(raw.data) as Json;
    Json item(String name) => said()[name]! as Json;
    String ref() => said()['ref']! as String;
    return switch (raw.event) {
      'hello' => Hello(Mac(item('mac'))),
      'mac' => MacChanged(Mac(item('mac'))),
      'reset' => const Reset(),
      'removed' => const Removed(),
      'needs' => NeedsChanged(NeedsItem(item('item'))),
      'needs_gone' => NeedsGone.from(said()),
      'held' => const HeldChanged(),
      'goal' => GoalChanged(GoalRow(item('goal'))),
      'goal_gone' => GoalGone(ref()),
      'goal_plan' => GoalPlanChanged(GoalPlan(item('plan'))),
      'goal_plan_gone' => GoalPlanGone(said()['id']! as int),
      'task' => TaskChanged(TaskRow(item('task'))),
      'task_gone' => TaskGone(ref()),
      'idea' => IdeaChanged(IdeaRow(item('idea'))),
      'idea_gone' => IdeaGone(ref()),
      'issue' => IssueChanged(IssueRow(item('issue'))),
      'issue_gone' => IssueGone(ref()),
      'releases' => ReleasesChanged(said()['project'] as String? ?? ''),
      'handled' => HandledChanged(said()['project'] as String?),
      _ => null,
    };
  }
}

/// The first on every stream.
class Hello extends MacEvent {
  const Hello(this.mac);
  final Mac mac;
}

class MacChanged extends MacEvent {
  const MacChanged(this.mac);
  final Mac mac;
}

/// Events were missed: what's on the screen has to be read again.
class Reset extends MacEvent {
  const Reset();
}

/// This phone was removed on the Mac.
class Removed extends MacEvent {
  const Removed();
}

class NeedsChanged extends MacEvent {
  const NeedsChanged(this.item);
  final NeedsItem item;
}

class NeedsGone extends MacEvent {
  NeedsGone.from(Json json) : key = json['key']! as String, how = json['how'] as String?, at = maybeDate(json['at']);
  final String key;
  final String? how;
  final DateTime? at;
}

/// The answers that wait for work hours changed.
class HeldChanged extends MacEvent {
  const HeldChanged();
}

class GoalChanged extends MacEvent {
  const GoalChanged(this.goal);
  final GoalRow goal;
}

class GoalGone extends MacEvent {
  const GoalGone(this.ref);
  final String ref;
}

class GoalPlanChanged extends MacEvent {
  const GoalPlanChanged(this.plan);
  final GoalPlan plan;
}

class GoalPlanGone extends MacEvent {
  const GoalPlanGone(this.id);
  final int id;
}

class TaskChanged extends MacEvent {
  const TaskChanged(this.task);
  final TaskRow task;
}

class TaskGone extends MacEvent {
  const TaskGone(this.ref);
  final String ref;
}

class IdeaChanged extends MacEvent {
  const IdeaChanged(this.idea);
  final IdeaRow idea;
}

class IdeaGone extends MacEvent {
  const IdeaGone(this.ref);
  final String ref;
}

class IssueChanged extends MacEvent {
  const IssueChanged(this.issue);
  final IssueRow issue;
}

class IssueGone extends MacEvent {
  const IssueGone(this.ref);
  final String ref;
}

class ReleasesChanged extends MacEvent {
  const ReleasesChanged(this.project);
  final String project;
}

/// Null when it isn't said whose.
class HandledChanged extends MacEvent {
  const HandledChanged(this.project);
  final String? project;
}
