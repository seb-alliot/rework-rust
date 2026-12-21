// ============================================================================
// GOOGLE APPS SCRIPT FOR KOTBO RECRUITMENT FORM
// ============================================================================
// This script sends form submissions to your Kotbo bot webhook
// Form: __FORM_NAME__
// ============================================================================

function onSubmit(e) {
  try {
    // Get the form response
    var formResponse = e.response;
    var itemResponses = formResponse.getItemResponses();
    
    // Build the data object
    var data = {
      timestamp: new Date().toISOString(),
      data: {}
    };
    
    // Extract all form fields
    for (var i = 0; i < itemResponses.length; i++) {
      var itemResponse = itemResponses[i];
      var question = itemResponse.getItem().getTitle();
      var answer = itemResponse.getResponse();
      
      // Handle different response types
      if (Array.isArray(answer)) {
        data.data[question] = answer;
      } else {
        data.data[question] = answer || '';
      }
    }
    
    // Send to Kotbo webhook
    var options = {
      'method': 'post',
      'contentType': 'application/json',
      'headers': {
        'Authorization': 'Bearer __API_KEY__',
        'X-Kotbo-Guild-ID': '__GUILD_ID__'
      },
      'payload': JSON.stringify(data),
      'muteHttpExceptions': true
    };
    
    var response = UrlFetchApp.fetch('__WEBHOOK_URL__', options);
    var responseCode = response.getResponseCode();
    
    if (responseCode === 201 || responseCode === 200) {
      Logger.log('✅ Form submission sent successfully to Kotbo');
    } else {
      Logger.log('❌ Failed to send form submission. Status: ' + responseCode);
      Logger.log('Response: ' + response.getContentText());
    }
    
  } catch (error) {
    Logger.log('❌ Error in onSubmit: ' + error.toString());
  }
}

// ============================================================================
// SETUP INSTRUCTIONS
// ============================================================================
// 1. Open your Google Form
// 2. Click on "Extensions" > "Apps Script"
// 3. Delete any existing code
// 4. Paste this entire script
// 5. Save the project (Ctrl+S or Cmd+S)
// 6. Click on the clock icon (Triggers) in the left sidebar
// 7. Click "+ Add Trigger"
// 8. Configure:
//    - Choose which function to run: onSubmit
//    - Select event source: From form
//    - Select event type: On form submit
// 9. Click "Save" and authorize the script
// 10. Test your form!
// ============================================================================
