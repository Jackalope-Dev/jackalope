import assert from 'node:assert/strict';
import test from 'node:test';
import {
  humanAnswer,
  instructionSteps,
  multiAnswer,
  opensOnPhone,
  questionShape,
  shownAnswer,
} from '../src/answers.ts';

const prompt = (fields) => ({
  id: 'q',
  runId: 'r',
  question: 'Which?',
  inputType: 'choice',
  options: [],
  status: 'pending',
  createdAt: '2026-11-01T10:00:00Z',
  ...fields,
});

test('each kind of question gets the controls that answer it in a tap or two', () => {
  assert.equal(questionShape(prompt({ inputType: 'text' })).kind, 'text');
  assert.equal(questionShape(prompt({})).kind, 'text', 'a choice without options is typed');
  assert.deepEqual(questionShape(prompt({ inputType: 'confirmation' })), {
    kind: 'confirm',
    yes: 'Yes, proceed',
    no: 'No, adjust',
  });
  assert.deepEqual(questionShape(prompt({ options: ['A', 'B', 'A'] })), {
    kind: 'choice',
    options: ['A', 'B'],
    other: true,
  });
  assert.equal(questionShape(prompt({ options: ['A', 'B'], allowOther: false })).other, false);
  assert.equal(questionShape(prompt({ options: ['A', 'B'], multiSelect: true })).kind, 'multi');
  assert.equal(questionShape(prompt({ inputType: 'multiChoice', options: ['A'] })).kind, 'multi');
  assert.equal(
    questionShape(
      prompt({
        inputType: 'humanAction',
        humanAction: { kind: 'sign_in', instructions: 'Sign in' },
      }),
    ).kind,
    'human',
  );
});

test('a permission request is Allow or Deny and sends the option the agent listed', () => {
  assert.deepEqual(questionShape(prompt({ options: ['Allow once', 'Deny'] })), {
    kind: 'permission',
    allow: 'Allow once',
    deny: 'Deny',
    more: [],
  });
  assert.deepEqual(questionShape(prompt({ options: ['Allow once', 'Allow always', 'Deny'] })), {
    kind: 'permission',
    allow: 'Allow once',
    deny: 'Deny',
    more: ['Allow always'],
  });
  // Ordinary choices that happen to start with yes or no stay a list.
  assert.equal(questionShape(prompt({ options: ['Yes', 'No', 'Later', 'Never'] })).kind, 'choice');
  assert.equal(questionShape(prompt({ options: ['Deny', 'Reject'] })).kind, 'choice');
  assert.equal(questionShape(prompt({ options: ['Node 20', 'Node 22'] })).kind, 'choice');
});

test('answers travel in the shapes the desktop sends', () => {
  assert.equal(multiAnswer(['A', 'B', 'C'], new Set(['C', 'A'])), '["A","C"]');
  assert.equal(humanAnswer('Done', '  '), 'Done');
  assert.equal(humanAnswer('Declined', ' no card here '), 'Declined\nNote: no card here');
  assert.equal(shownAnswer('["A","C"]'), 'A, C');
  assert.equal(shownAnswer('[not json'), '[not json');
  assert.equal(shownAnswer(null), '');
});

test('instructions split into steps only when every line is one', () => {
  assert.deepEqual(instructionSteps('1. Open it\n2) Sign in\n- Approve'), [
    'Open it',
    'Sign in',
    'Approve',
  ]);
  assert.deepEqual(instructionSteps('Open the dashboard and sign in.'), [
    'Open the dashboard and sign in.',
  ]);
  assert.deepEqual(instructionSteps('Do this:\n1. One\n2. Two'), ['Do this:\n1. One\n2. Two']);
});

test('only https links open on the phone', () => {
  assert.equal(opensOnPhone('https://example.com'), true);
  assert.equal(opensOnPhone('http://example.com'), false);
  assert.equal(opensOnPhone('x-apple.systempreferences:com.apple.preference.security'), false);
  assert.equal(opensOnPhone(undefined), false);
});
