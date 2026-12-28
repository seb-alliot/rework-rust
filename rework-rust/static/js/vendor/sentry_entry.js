// What `js/shared/tracking/error_tracking.js` takes from Sentry, built into one file.
// Rebuild after an update of `@sentry/browser`, from `rework-rust/`:
// bun build static/js/vendor/sentry_entry.js --outfile static/js/vendor/sentry.js --format esm --target browser --conditions production --minify
export { captureException, init, withScope } from '@sentry/browser';
